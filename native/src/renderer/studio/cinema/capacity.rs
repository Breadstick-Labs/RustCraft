//! Admission estimates for work retained at one time. This is an operator
//! setting, never a value supplied by a script or an MCP client.
use super::*;
use std::io::Read;

const MIB: u64 = 1 << 20;
const SETTING: &str = "RUSTCRAFT_STUDIO_MEMORY_MIB";

pub(super) fn limit() -> Result<u64> {
    let Some(raw) = std::env::var_os(SETTING) else {
        return Ok(1024 * MIB);
    };
    raw.to_str()
        .and_then(|v| v.parse::<u64>().ok())
        .and_then(|n| n.checked_mul(MIB))
        .filter(|&n| n > 0 && n <= isize::MAX as u64)
        .with_context(|| format!("Set {SETTING} to a positive memory budget in MiB"))
}

pub(super) fn check(what: &str, bytes: u64) -> Result<()> {
    let budget = limit()?;
    ensure!(
        bytes <= budget,
        "{what} requires about {} MiB (budget {} MiB). Split the work or raise {SETTING} if memory permits.",
        bytes.div_ceil(MIB),
        budget / MIB
    );
    Ok(())
}

// Leave room for the original, edits, UTF-8/JSON encoding and parser input.
pub(super) fn source_size(bytes: usize) -> Result<()> {
    check(
        "Script source with working copies",
        (bytes as u64).saturating_mul(8),
    )
}

pub(super) fn read(file: &fs::File) -> Result<String> {
    let max = limit()? / 8;
    let mut source = String::new();
    file.take(max + 1).read_to_string(&mut source)?;
    source_size(source.len())?;
    Ok(source)
}

pub(super) fn stage(radius: i32) -> Result<()> {
    ensure!(radius > 0, "use a positive world radius");
    let side = radius as u64 * 2 + 3; // lighting border
    // Include the voxel column, cached light and working mesh space.
    check(
        "Stage columns",
        side.saturating_mul(side).saturating_mul(512 * 1024),
    )
}

pub(super) fn image([w, h]: [u32; 2], samples: u32) -> Result<()> {
    ensure!(w >= 16 && h >= 16, "use at least 16 pixels per side");
    let pixels = u64::from(w) * u64::from(h);
    // 2x supersampling, depth, aligned readback, accumulation and final RGBA.
    let bytes = pixels.saturating_mul(if samples <= 64 { 64 } else { 96 });
    let cameras = u64::from(samples) * std::mem::size_of::<Camera>() as u64;
    check(
        "Frame buffers and shutter data",
        bytes.saturating_add(cameras),
    )?;
    ensure!(
        pixels <= u64::from(u32::MAX) / 4,
        "image exceeds the pixel indexing range"
    );
    Ok(())
}

/// Source size alone misses expansion from short declarations, sparse
/// keyframe trees and particularly the built-in cottage animation.
pub(super) struct ParserBudget {
    bytes: u64,
    limit: u64,
}

impl ParserBudget {
    pub fn new(bytes: usize) -> Result<Self> {
        source_size(bytes)?;
        Ok(Self {
            bytes: bytes as u64,
            limit: limit()?,
        })
    }

    pub fn charge(&mut self, command: &str, line: usize) -> Result<()> {
        let overhead = match command {
            "build" => 256 * 1024,
            "vehicle" | "mob" | "young" | "projectile" | "drop" | "player" | "shot" => 2048,
            _ => 1024,
        };
        self.bytes = self
            .bytes
            .saturating_add(overhead)
            .saturating_add((line as u64).saturating_mul(24));
        if self.bytes > self.limit {
            check("Compiled script", self.bytes)?;
        }
        Ok(())
    }
}
