//! The target uses the same sided transfer rules as a hopper. A refused
//! dropper transfer stays at the source. A crafter ejects the excess.
use super::*;

impl Life {
    pub(in crate::life) fn automate(&mut self, w: &mut World, p: Cell) {
        let b = at(w, p);
        let Some(pose) = b.automation() else { return };
        let Some(device) = self.automation.get(&p).filter(|d| d.matches(b)) else {
            return;
        };
        let crafter = device.crafter;
        let slots = device.slots;
        let mut products = Vec::new();
        let mut selected = None;
        if crafter {
            if let Some(result) =
                crafter_result(&slots).or_else(|| self.enlarge_in_crafter(w, &slots))
            {
                products.push(result);
                products.extend(
                    slots
                        .into_iter()
                        .flatten()
                        .filter_map(|item| crate::crafting::container_item(item, result)),
                );
            }
        } else {
            let mut occupied = slots
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.map(|s| (i, s)));
            let count = occupied.clone().count();
            if count != 0 {
                let seed = p.into_iter().fold(w.seed() ^ self.time, |seed, x| {
                    crate::environment::mix(seed ^ x as u64)
                });
                if let Some((i, s)) = occupied.nth((seed % count as u64) as usize) {
                    selected = Some(i);
                    products.push(Stack { count: 1, ..s });
                }
            }
        }
        if products.is_empty() {
            self.machines.automation_feedback(w, p, self.time, false);
            return;
        }
        // A crafter always commits a valid recipe, ejecting any excess.
        if crafter && products[0].id == 4378 {
            self.crafted_crafter(p);
        }

        let target = offset(p, pose.front);
        let block = at(w, target);
        let destination = self.hopper_port(w, target, &Contact::storage(self));
        let container = !matches!(destination, Port::Free | Port::Covered)
            || block.is_chest() && block.launch_id() != 240;
        let blocked = block.is_chest() && self.accessible_halves(w, target).is_none()
            || block.launch_id() == 4377 && block.automation().is_some_and(|a| a.triggered);

        for mut stack in products {
            if container && !blocked {
                while stack.count > 0 && self.send_one(w, destination, stack, pose.front[1] < 0) {
                    stack.count -= 1;
                }
            }
            if stack.count > 0 {
                if container && !crafter {
                    return;
                }
                self.drop_stack(mechanisms::loose_outlet(w, target, pose.front), stack);
            }
        }
        let device = self.automation.get_mut(&p).unwrap();
        if let Some(i) = selected {
            consume(&mut device.slots[i]);
        } else {
            for slot in &mut device.slots {
                consume(slot);
            }
        }
        if crafter || !container {
            self.machines.automation_feedback(w, p, self.time, true);
        }
    }
}
