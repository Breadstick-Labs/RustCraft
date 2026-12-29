use super::*;

impl Life {
    /// Exchange the last vessel in place. Keep a partial stack selected
    /// and deliver the product separately, including its captured contents.
    pub(in crate::life) fn fill_container(
        &mut self,
        actor: &mut Explorer,
        slot: usize,
        at: Point,
        product: Stack,
    ) {
        if actor.mode == crate::progress::Mode::Creative {
            let items = &mut actor.pack.items;
            // Offer one sample per vessel and contents. Each bowl of stew and each
            // captured sulfur cube still gets its own slot if available.
            if matches!(product.id, 325..=327 | 335 | 373 | 374 | 652)
                && items
                    .belt
                    .iter()
                    .chain(&items.bag)
                    .flatten()
                    .any(|s| s.matches(product))
            {
                return;
            }
            let _ = items.insert(product);
            return;
        }
        consume(actor.held_mut(slot));
        if actor.held(slot).is_none() {
            *actor.held_mut(slot) = Some(product);
        } else if let Some(extra) = actor.pack.items.insert(product) {
            self.drop_stack(at, extra);
        }
    }
}
