//! Bounded, best-fit reuse of gameplay buffers. All writes go on the same
//! queue as previous submissions. A submitted draw sees its original data,
//! a later draw sees the replacement. Studio can record several views in
//! one submission and deliberately does not opt into this pool.
use std::ops::Range;

const FREE_COUNT: usize = 32;
const FREE_BYTES: u64 = 2 * 1024 * 1024;
const SHADOW_BYTES: usize = 2 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Cache {
    free: Vec<wgpu::Buffer>,
    pub(super) free_bytes: u64,
    pub(super) shadows: usize,
}

pub(super) fn capacity(bytes: u64) -> u64 {
    if bytes < 4096 {
        bytes
    } else {
        bytes.next_multiple_of(4096)
    }
}

pub(super) fn fits(size: u64, bytes: u64) -> bool {
    bytes <= size && size <= capacity(bytes).max(bytes + bytes / 4)
}

impl Cache {
    pub(super) fn take(&mut self, bytes: u64) -> Option<wgpu::Buffer> {
        let i = self
            .free
            .iter()
            .enumerate()
            .filter(|(_, buf)| fits(buf.size(), bytes))
            .min_by_key(|(_, buf)| buf.size())?
            .0;
        let buffer = self.free.swap_remove(i);
        self.free_bytes -= buffer.size();
        Some(buffer)
    }

    pub(super) fn recycle(&mut self, buffer: wgpu::Buffer) -> bool {
        if self.free.len() >= FREE_COUNT || self.free_bytes + buffer.size() > FREE_BYTES {
            return false;
        }
        self.free_bytes += buffer.size();
        self.free.push(buffer);
        true
    }

    // Most columns are never edited. Remember actual bytes only on a
    // replacement, so a repeated edit can avoid unchanged writes exactly.
    pub(super) fn remember(&mut self, bytes: &[u8]) -> Option<Box<[u8]>> {
        if bytes.len() > SHADOW_BYTES - self.shadows {
            return None;
        }
        self.shadows += bytes.len();
        Some(bytes.into())
    }
}

// A single aligned write. Preserve both ends only for equal-sized payloads.
// Shrinking a prefix without writing is safe. Draw counts bound all reads.
pub(super) fn changed(old: &[u8], new: &[u8]) -> Range<usize> {
    let words = new.as_chunks::<4>().0;
    let previous = old.as_chunks::<4>().0;
    let start = words
        .iter()
        .zip(previous)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = if words.len() == previous.len() {
        words[start..]
            .iter()
            .zip(&previous[start..])
            .rev()
            .take_while(|(a, b)| a == b)
            .count()
    } else {
        0
    };
    start * 4..(words.len() - suffix) * 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_copy_exactly_one_aligned_range_including_growth_and_relocated_origin() {
        let original: Vec<u8> = (0..64).collect();
        for length in (0..=96).step_by(4) {
            for at in 0..=length {
                let mut after: Vec<u8> = (0..length as u8).collect();
                if at < length {
                    after[at] ^= 1;
                }
                let range = changed(&original, &after);
                assert!(range.start.is_multiple_of(4) && range.end.is_multiple_of(4));
                let mut device = original.clone();
                device.resize(length, 0xff);
                device[range.clone()].copy_from_slice(&after[range.clone()]);
                assert_eq!(device, after);
                if length == 64 && at < length {
                    assert_eq!(range.len(), 4);
                }
                if at == length && length <= 64 {
                    assert!(range.is_empty());
                }
            }
        }
    }

    #[test]
    fn bounded_shadows_and_allocation_slack() {
        let mut cache = Cache::default();
        for _ in 0..32 {
            assert!(cache.remember(&[0; 65536]).is_some());
        }
        assert!(cache.remember(&[0; 4]).is_none());
        assert_eq!(cache.shadows, SHADOW_BYTES);
        assert!(fits(capacity(8196), 8196));
        assert!(!fits(8192, 8196));
        assert!(!fits(65536, 8192));
    }
}
