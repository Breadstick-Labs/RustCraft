use super::*;

const RADIUS: i32 = 8;

fn bed(w: &World, head: Cell) -> bool {
    let Some(block) = w.loaded_block(head) else {
        return false;
    };
    let foot = if block == Block::Bed {
        head
    } else if !block.is_straw_bed()
        && block.is_bed_head()
        && let Some((foot, other)) = block.bed_partner(head)
        && w.loaded_block(foot) == Some(other)
    {
        foot
    } else {
        return false;
    };
    [head, foot].into_iter().all(|[x, y, z]| {
        y > w.min_y()
            && y + 2 < w.max_y()
            && w.loaded_block([x, y - 1, z]).is_some_and(|b| b.is_solid())
            && (1..=2).all(|dy| w.loaded_block([x, y + dy, z]) == Some(Block::Air))
    })
}

impl Life {
    /// Small settlements share a census. Count beds, not blocks. Require
    /// a clear approach, and count newborns immediately so two families
    /// cannot both take the last space during one tick.
    pub(in crate::life::wildlife) fn spare_bed(&self, w: &mut World, where_: Point) -> bool {
        if self.entities.len() >= 256 {
            return false;
        }
        let [x, y, z] = cell(where_);
        let residents = self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && e.villager().is_some()
                    && dist(e.at, where_) <= (RADIUS * RADIUS) as f32
            })
            .count();
        let mut beds = 0;
        for dz in -RADIUS..=RADIUS {
            for dx in -RADIUS..=RADIUS {
                if dx * dx + dz * dz > RADIUS * RADIUS {
                    continue;
                }
                for dy in -1..=1 {
                    let head = [x + dx, y + dy, z + dz];
                    if bed(w, head)
                        && !self
                            .occupied
                            .as_ref()
                            .is_some_and(|occupied| occupied.contains(&head))
                        && clear_line(w, above(where_, 1.4), above(center(head), 1.))
                    {
                        beds += 1;
                        if beds > residents {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

pub(in crate::life::wildlife) fn child(
    w: &World,
    at: Point,
    a: &Entity,
    b: &Entity,
    now: u64,
) -> u8 {
    let origin = match mix(w.seed() ^ a.id.rotate_left(27) ^ b.id ^ now.rotate_left(7)) % 4 {
        0 => a.villager().unwrap().origin,
        1 => b.villager().unwrap().origin,
        _ => Origin::at(w, at),
    };
    Outfit::newcomer(origin).code()
}

#[test]
fn a_straw_bed_is_not_villager_housing() {
    let mut w = World::new(79);
    let head = [0, 116, 0];
    for z in 0..2 {
        w.set(0, 115, z, Block::Stone);
    }
    for foot in [Block::YellowBedFootNorth, Block::StrawBedFootNorth] {
        w.set(0, 116, 1, foot);
        w.set(0, 116, 0, foot.bed_partner([0, 116, 1]).unwrap().1);
        assert_eq!(bed(&w, head), foot == Block::YellowBedFootNorth);
    }
}
