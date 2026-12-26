//! A rack owns one raw item per corner. It is not a container port:
//! only the loose products can be picked up by a hopper below.
use super::*;
use std::collections::BTreeMap;

const COOK_TICKS: u16 = 600;

fn product(raw: u16) -> Option<Stack> {
    match raw {
        319
        | 349
        | 363
        | 365
        | 411
        | 423
        | crate::fish::RAW_SALMON
        | crate::orchard::POTATO
        | 4279 => Furnace::result_for(Stack::one(raw)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Rack {
    block: u16,
    // Raw item ID and elapsed ticks. All campfire recipes use metadata zero.
    slots: [Option<(u16, u16)>; 4],
}

impl Rack {
    fn items(&self) -> [Option<Stack>; 4] {
        self.slots.map(|slot| slot.map(|(id, _)| Stack::one(id)))
    }
}

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<Cell, Rack>, D::Error> {
    let mut fires = BTreeMap::new();
    for (p, rack) in Vec::<(Cell, Rack)>::deserialize(d)? {
        if !apiary::in_bounds(p)
            || !matches!(rack.block, 4246 | 4247)
            || rack.slots.iter().all(Option::is_none)
            || rack
                .slots
                .iter()
                .flatten()
                .any(|&(id, elapsed)| elapsed >= COOK_TICKS || product(id).is_none())
            || fires.insert(p, rack).is_some()
        {
            return Err(serde::de::Error::custom("invalid or duplicate campfire"));
        }
    }
    Ok(fires)
}

impl Life {
    /// The view carries raw, unstacked foods only. Reject ambiguous cells
    /// before submitting any of their geometry to the renderer.
    pub fn valid_campfire_view(view: &CampfireView) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        view.len() <= 256
            && view.iter().all(|(cell, slots)| {
                apiary::in_bounds(*cell)
                    && seen.insert(*cell)
                    && slots.iter().any(Option::is_some)
                    && slots
                        .iter()
                        .flatten()
                        .all(|item| item.count == 1 && item.meta == 0 && product(item.id).is_some())
            })
    }

    pub fn campfire_items(&self, p: Cell) -> [Option<Stack>; 4] {
        self.campfires.get(&p).map_or([None; 4], Rack::items)
    }

    /// Only occupied racks need food meshes. Slots stay in place as their
    /// neighbors finish and are refilled.
    pub fn campfires(&self) -> impl Iterator<Item = (Cell, [Option<Stack>; 4])> + '_ {
        self.campfires.iter().map(|(&p, rack)| (p, rack.items()))
    }

    /// Stable ties keep the visible set fixed across saves and network updates.
    pub fn campfire_view(&self, feet: [f32; 3]) -> CampfireView {
        let mut nearby: Vec<_> = self
            .campfires
            .iter()
            .filter_map(|(&cell, rack)| {
                let d = dist(feet, center(cell));
                (d <= 32. * 32.).then_some((d, cell, rack))
            })
            .collect();
        nearby.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        nearby
            .into_iter()
            .take(256)
            .map(|(_, cell, rack)| (cell, rack.items()))
            .collect()
    }

    pub(super) fn use_campfire(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        hand: Stack,
    ) -> bool {
        let Some((p, face)) = aim.hit else {
            return false;
        };
        let fire = at(world, p);
        if !fire.is_campfire() || !hand.valid() || dist(aim.feet, center(p)) > 36. {
            return false;
        }
        let creative = actor.mode == crate::progress::Mode::Creative;
        let held = &mut actor.pack.items.belt[aim.slot];
        if hand.meta == 0 && product(hand.id).is_some() {
            let rack = self.campfires.entry(p).or_insert(Rack {
                block: fire.launch_id(),
                slots: [None; 4],
            });
            let Some(slot) = rack.slots.iter_mut().find(|slot| slot.is_none()) else {
                return false;
            };
            *slot = Some((hand.id, 0));
            if !creative {
                consume(held);
            }
        } else {
            let light =
                ignition::igniter(hand.id) && !fire.campfire_lit() && !fire.is_waterlogged();
            let douse = crate::equipment(hand.id).kind == crate::EquipmentKind::Shovel
                && fire.campfire_lit()
                && face[1] >= p[1];
            if !(light || douse) || !self.change(world, p, fire.with_campfire_lit(light)) {
                return false;
            }
            if light {
                actor.finish_ignition(aim.slot, self.time);
                return true;
            }
            if !creative {
                crate::use_tool(held, self.time);
            }
        }
        actor.journal.use_item(hand.id);
        true
    }

    pub(super) fn release_campfire(&mut self, p: Cell) {
        if let Some(rack) = self.campfires.remove(&p) {
            for item in rack.items().into_iter().flatten() {
                self.drop_stack(center(p), item);
            }
        }
    }

    pub(super) fn tick_campfires(&mut self, world: &World) {
        let mut drops = Vec::new();
        self.campfires.retain(|&p, rack| {
            // Do not generate a distant column just to check an old rack.
            let Some(block) = world.loaded_block(p) else {
                return true;
            };
            if block.launch_id() != rack.block {
                drops.extend(rack.items().into_iter().flatten().map(|item| (p, item)));
                return false;
            }
            for slot in &mut rack.slots {
                let Some((raw, elapsed)) = slot else { continue };
                if !block.campfire_lit() {
                    *elapsed = elapsed.saturating_sub(2);
                    continue;
                }
                *elapsed += 1;
                if *elapsed == COOK_TICKS {
                    drops.push((p, product(*raw).expect("validated campfire input")));
                    *slot = None;
                }
            }
            rack.slots.iter().any(Option::is_some)
        });
        for ([x, y, z], item) in drops {
            self.drop_stack([x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5], item);
        }
    }
}

#[cfg(test)]
mod tests;
