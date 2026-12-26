use super::*;

impl Brain {
    pub(super) fn call_for_help(&mut self, now: u64, id: u64, age: u32) {
        // Ten selector passes. A newly created mob also runs the selector
        // on its first tick. A second hit never postpones the first call.
        let phase = (u64::from(age) ^ id) & 1;
        let delay = if age == 0 { 18 + phase } else { 20 - phase };
        self.wake_at.get_or_insert(now.saturating_add(delay));
    }
}

// Visit the current coordinate first, then alternate outward on either side.
fn offsets(limit: i32) -> impl Iterator<Item = i32> {
    std::iter::once(0).chain((1..=limit).flat_map(|n| [n, -n]))
}

impl Life {
    pub(super) fn wake_hosts(
        &mut self,
        w: &mut World,
        [x, y, z]: Cell,
        mut draw: u64,
        grief: bool,
    ) {
        for dy in offsets(5) {
            for dx in offsets(10) {
                for dz in offsets(10) {
                    let at = [x + dx, y + dy, z + dz];
                    let Some(host) = w.loaded_block(at).and_then(Block::infested_host) else {
                        continue;
                    };
                    if !self.change(w, at, if grief { Block::Air } else { host }) {
                        continue;
                    }
                    if grief {
                        self.release_silverfish(at);
                    }
                    // Every successful change has its own chance to end the
                    // call. Air and unavailable columns don't consume a roll.
                    if draw & 1 == 0 {
                        return;
                    }
                    draw = mix(draw);
                }
            }
        }
    }
}

// An idle selector pass has one chance in five to try a single face.
// Trying the remaining faces would make a bare floor as good as a tunnel.
pub(super) fn burrow_site(e: &Entity, draw: u64) -> Option<Cell> {
    if (e.age != 1 && (u64::from(e.age) ^ e.id) & 1 != 0) || !draw.is_multiple_of(5) {
        return None;
    }
    let mut at = cell(e.at);
    let face = draw / 5 % 6;
    at[(face / 2) as usize] += if face & 1 == 0 { 1 } else { -1 };
    Some(at)
}
