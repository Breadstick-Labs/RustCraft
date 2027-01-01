use super::*;

/// Preview recipes that need no world state. For map enlargement, also
/// check the viewer's paper result. Only a pulse can take the output.
pub fn crafter_result(slots: &[Option<Stack>]) -> Option<Stack> {
    crate::CraftGrid {
        slots: slots.try_into().ok()?,
    }
    .result(true)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Device {
    pub(super) crafter: bool,
    pub(super) disabled: u16,
    pub(super) slots: [Option<Stack>; 9],
}

impl Device {
    fn enabled(&self, i: usize) -> bool {
        i < 9 && self.disabled & (1 << i) == 0
    }

    pub(super) fn slot(&mut self, i: u8) -> Option<&mut Option<Stack>> {
        let i = usize::from(i);
        self.enabled(i).then(|| &mut self.slots[i])
    }

    pub(super) fn matches(&self, b: Block) -> bool {
        b.launch_id() == if self.crafter { 4378 } else { 4377 }
    }

    pub(super) fn insert(&mut self, s: Stack, capacity: u8) -> bool {
        // Only automatic input is balanced. Manual gestures address exact slots.
        let index = (0..9)
            .filter(|&i| {
                self.enabled(i) && self.slots[i].is_none_or(|v| v.matches(s) && v.count < capacity)
            })
            .min_by_key(|&i| {
                if self.crafter {
                    self.slots[i].map_or(0, |v| v.count)
                } else {
                    0
                }
            });
        index.is_some_and(|i| hoppers::insert(&mut self.slots[i], s, capacity))
    }
}

type Devices = std::collections::BTreeMap<Cell, Device>;
pub(super) fn restore<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Devices, D::Error> {
    let mut devices = Devices::new();
    for (p, device) in Vec::<(Cell, Device)>::deserialize(d)? {
        if !saved_cell(p[1])
            || device.disabled > 511
            || !device.crafter && device.disabled != 0
            || device
                .slots
                .iter()
                .enumerate()
                .any(|(i, s)| s.is_some_and(|s| !s.valid() || !device.enabled(i)))
            || devices.insert(p, device).is_some()
        {
            return Err(serde::de::Error::custom(
                "invalid or duplicate automation inventory",
            ));
        }
    }
    Ok(devices)
}

impl Life {
    pub(super) fn register_automation(&mut self, p: Cell, b: Block) {
        self.automation.entry(p).or_insert_with(|| Device {
            crafter: b.launch_id() == 4378,
            ..Device::default()
        });
    }

    pub(super) fn toggle_slot(&mut self, a: &mut Explorer, i: u8) -> bool {
        if let Station::Crafter(p, ref mut mask) = a.station
            && let Some(device) = self.automation.get_mut(&p)
            && device.slots.get(usize::from(i)) == Some(&None)
            && a.pack.cursor.is_none()
        {
            device.disabled ^= 1 << i;
            *mask = device.disabled;
            return true;
        }
        false
    }
}
