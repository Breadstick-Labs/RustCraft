use super::*;

impl Life {
    pub(super) fn relocate_shell(
        &mut self,
        w: &mut World,
        players: &[Observer],
        index: usize,
        mut roll: u64,
    ) -> bool {
        let resident = &self.entities[index];
        let p = cell(resident.at);
        for _ in 0..5 {
            let candidate = p.map(|n| {
                roll = mix(roll);
                n + (roll % 17) as i32 - 8
            });
            if candidate == p || candidate[1] <= w.min_y() {
                continue;
            }
            let Some(face) = self.surface(w, candidate, players, Some(resident.id), true) else {
                continue;
            };
            let offset = ATTACH[usize::from(face)];
            let support = std::array::from_fn(|i| candidate[i] + offset[i]);
            if w.loaded_block(support) == Some(Block::Bedrock) {
                continue;
            }
            let e = &mut self.entities[index];
            e.at = base(candidate);
            e.fleece = ShulkerShell {
                face,
                open: false,
                ..ShulkerShell::decode(e.fleece)
            }
            .encode();
            self.brains.remove(&e.id);
            return true;
        }
        false
    }

    pub(super) fn shell_hit(
        &mut self,
        w: &mut World,
        players: &[Observer],
        index: usize,
        shot: u64,
    ) {
        let resident = &self.entities[index];
        let roll = mix(w.seed() ^ self.time.rotate_left(17) ^ resident.id ^ shot.rotate_left(39));
        let escape = resident.health < Creature::Shulker.max_hp() / 2 && roll.is_multiple_of(4);
        if escape {
            self.relocate_shell(w, players, index, mix(roll));
            return;
        }
        let Some(lid) = resident.lid() else { return };
        let old = resident.at;
        let dye = ShulkerShell::decode(resident.fleece).dye;
        if !self.relocate_shell(w, players, index, mix(roll)) {
            return;
        }
        // Every other living shell intersecting the old open bounds plus
        // eight blocks costs one chance in five. Count an extended lid once.
        let nearby = |p: Point| {
            (0..3).all(|i| p[i] > old[i].min(lid[i]) - 9. && p[i] < old[i].max(lid[i]) + 9.)
        };
        let neighbors = self
            .entities
            .iter()
            .filter(|e| {
                e.id != self.entities[index].id
                    && e.health > 0
                    && matches!(e.body, Body::Creature(Creature::Shulker))
                    && (nearby(e.at) || e.lid().is_some_and(nearby))
            })
            .take(5)
            .count();
        if mix(roll.rotate_left(23)) % 5 < neighbors as u64 {
            return;
        }
        if let Some(face) = self.attachment(w, cell(old), players, None) {
            self.spawn_creature(old, Creature::Shulker);
            self.entities.last_mut().unwrap().fleece = ShulkerShell {
                face,
                open: false,
                dye,
            }
            .encode();
        }
    }
}
