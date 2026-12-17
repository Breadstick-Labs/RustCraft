use crate::{SMELTING, Stack, inventory::take_one, item};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Furnace {
    pub input: Option<Stack>,
    pub fuel: Option<Stack>,
    pub output: Option<Stack>,
    pub burn_left: u16,
    pub cook_ticks: u16,
}

impl Furnace {
    /// Resolve the actual stack, including its color. A launch wildcard
    /// (e.g. any kind of log) still selects the same recipe for every variant.
    pub fn result_for(stack: Stack) -> Option<Stack> {
        SMELTING
            .iter()
            .find(|(input, _)| input.accepts(stack))
            .map(|&(_, output)| output)
    }

    /// Progress belongs to the recipe. Fuel continues to burn across swaps.
    pub(crate) fn input_changed(&mut self, previous: Option<Stack>) {
        if previous.and_then(Self::result_for) != self.input.and_then(Self::result_for) {
            self.cook_ticks = 0;
        }
    }

    /// The next product if the current recipe fits the result slot, regardless of fuel.
    pub fn product(&self) -> Option<Stack> {
        let product = Self::result_for(self.input?)?;
        if let Some(held) = self.output
            && (!held.matches(product)
                || u16::from(held.count) + u16::from(product.count)
                    > u16::from(item(product.id)?.limit))
        {
            return None;
        }
        Some(product)
    }

    pub fn tick(&mut self) {
        self.burn_left = self.burn_left.saturating_sub(1);
        let Some(product) = self.product() else {
            self.cook_ticks = 0;
            return;
        };
        if self.burn_left == 0 {
            let duration = self.fuel.and_then(|f| item(f.id)).map_or(0, |i| i.fuel);
            if duration == 0 {
                self.cook_ticks = 0;
                return;
            }
            if take_one(&mut self.fuel).is_some_and(|s| s.id == 327) {
                self.fuel = Some(Stack::one(325));
            }
            self.burn_left = duration;
        }
        self.cook_ticks += 1;
        if self.cook_ticks == 200 {
            take_one(&mut self.input);
            match &mut self.output {
                Some(s) => s.count += product.count,
                slot => *slot = Some(product),
            }
            self.cook_ticks = 0;
        }
    }
}
