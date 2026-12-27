use crate::{Ingredient, SMELTING, Stack, inventory::take_one, item};
use rustcraft_voxel::Block;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Furnace {
    // Every writer includes all three slots, even when a slot is empty.
    #[serde(deserialize_with = "Option::deserialize")]
    pub input: Option<Stack>,
    #[serde(deserialize_with = "read_fuel")]
    pub fuel: Option<Stack>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub output: Option<Stack>,
    pub burn_left: u16,
    pub cook_ticks: u16,
}

fn read_fuel<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<Stack>, D::Error> {
    let fuel = Option::<Stack>::deserialize(de)?;
    if fuel.is_some_and(|s| s.id == 325 && s.count != 1) {
        return Err(serde::de::Error::custom(
            "only one bucket fits in a furnace",
        ));
    }
    Ok(fuel)
}

impl Furnace {
    /// Match the whole stack. Nether stems share their item ID with logs
    /// but do not make charcoal.
    fn recipe(mut stack: Stack) -> Option<&'static (Ingredient, Stack)> {
        // Wear and enchantments never change the equipment's metal. Check
        // the actual stack before looking up the undamaged recipe.
        if matches!(stack.id, 535..=537 | 725..=728) {
            if !stack.valid() {
                return None;
            }
            stack.meta = 0;
        }
        SMELTING.iter().find(|(input, _)| input.accepts(stack))
    }

    pub fn result_for(stack: Stack) -> Option<Stack> {
        Self::recipe(stack).map(|&(_, output)| output)
    }

    /// Resolve against the station in the world. Keep the old five-field
    /// furnace payload shared by saves, local inventory and network views.
    pub fn result_at(block: Block, stack: Stack) -> Option<Stack> {
        match block.launch_id() {
            61 | 62 => Self::result_for(stack),
            4294 if stack.valid() => {
                // Tools and armor may already be worn or enchanted. Do not
                // interpret damage as a material variant or return the wear.
                let nugget = match stack.id {
                    256..=258 | 267 | 292 | 302..=309 | 417 => 452,
                    283..=286 | 294 | 314..=317 => 371,
                    722 => 606,
                    535..=537 | 725..=728 => return Self::result_for(stack),
                    _ if stack.meta != 0
                        && !matches!((stack.id, stack.meta), (218, 1) | (162, 5)) =>
                    {
                        return None;
                    }
                    _ => {
                        return Self::result_for(stack).filter(|s| {
                            matches!(
                                (s.id, s.meta),
                                (263..=266 | 331 | 371 | 388 | 452 | 560 | 605 | 606 | 647, 0)
                                    | (351, 4)
                            )
                        });
                    }
                };
                Some(Stack::one(nugget))
            }
            4295 if stack.meta == 0 && stack.valid() => Self::result_for(stack).filter(|s| {
                matches!(
                    s.id,
                    320 | 350
                        | 364
                        | 366
                        | 412
                        | 424
                        | crate::fish::COOKED_SALMON
                        | crate::orchard::BAKED_POTATO
                        | 656
                )
            }),
            _ => None,
        }
    }

    pub fn cook_time(block: Block) -> u16 {
        if matches!(block.launch_id(), 4294 | 4295) {
            100
        } else {
            200
        }
    }

    /// Equipment takes the full ten seconds to recycle even in a blast
    /// furnace. Burn rate still depends on the station, independent of input.
    pub fn recipe_ticks(&self, block: Block) -> u16 {
        if block.launch_id() == 4294
            && self
                .input
                .and_then(|s| Self::result_at(block, s))
                .is_some_and(|s| matches!(s.id, 371 | 452 | 606))
        {
            200
        } else {
            Self::cook_time(block)
        }
    }

    /// Progress belongs to the recipe. Swapping emerald ore grades
    /// changes the recipe even though both produce the same gem.
    pub(crate) fn input_changed(&mut self, previous: Option<Stack>) {
        // Distinct recyclable equipment has no ordinary smelting recipe.
        if previous.map(|s| s.id) != self.input.map(|s| s.id)
            || previous.and_then(Self::recipe) != self.input.and_then(Self::recipe)
        {
            self.cook_ticks = 0;
        }
    }

    /// The next product if the current recipe fits the result slot, regardless of fuel.
    pub fn product(&self) -> Option<Stack> {
        self.product_at(Block::Furnace)
    }

    pub fn product_at(&self, block: Block) -> Option<Stack> {
        let product = Self::result_at(block, self.input?)?;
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
        self.tick_at(Block::Furnace);
    }

    pub fn tick_at(&mut self, block: Block) {
        let cook_time = self.recipe_ticks(block);
        self.burn_left = self.burn_left.saturating_sub(1);
        // Without heat or a possible ignition, residual progress cools
        // even if there is no room for another finished item.
        if self.burn_left == 0 && (self.fuel.is_none() || self.input.is_none()) {
            self.cook_ticks = self.cook_ticks.saturating_sub(2).min(cook_time);
            return;
        }
        let Some(product) = self.product_at(block) else {
            self.cook_ticks = 0;
            return;
        };
        if self.burn_left == 0 {
            let duration = self.fuel.map_or(0, Stack::fuel_ticks) / (200 / Self::cook_time(block));
            if duration == 0 {
                // A bucket left after burning lava fails to ignite.
                self.cook_ticks = 0;
                return;
            }
            if self.cook_ticks > 0 && self.cook_ticks < cook_time {
                // Reignition restores the fraction already cooked. The
                // single-precision round trip can advance it by one tick.
                let total = f32::from(cook_time);
                let fraction = f32::from(self.cook_ticks) / total;
                self.cook_ticks = (fraction * total).ceil() as u16;
            }
            if take_one(&mut self.fuel).is_some_and(|s| s.id == 327) {
                self.fuel = Some(Stack::one(325));
            }
            self.burn_left = duration;
        }
        if self.cook_ticks >= cook_time {
            self.cook_ticks = 0;
        }
        self.cook_ticks += 1;
        if self.cook_ticks == cook_time {
            if take_one(&mut self.input).is_some_and(|s| s.id == 4232)
                && self.fuel == Some(Stack::one(325))
            {
                self.fuel = Some(Stack::one(326));
            }
            match &mut self.output {
                Some(s) => s.count += product.count,
                slot => *slot = Some(product),
            }
            self.cook_ticks = 0;
        }
    }
}

#[test]
fn cooling_requires_an_empty_fuel_slot() {
    for block in [Block::Furnace, Block::SmokerWest] {
        for fuel in [Some(Stack::one(325)), Some(Stack::one(326)), None] {
            let mut station = Furnace {
                input: Some(Stack::one(365)),
                fuel,
                burn_left: 1,
                cook_ticks: 40,
                ..Default::default()
            };
            station.tick_at(block);
            assert_eq!(
                station.cook_ticks,
                if fuel.is_none() { 38 } else { 0 },
                "{block:?}, {fuel:?}"
            );
            assert_eq!(station.fuel, fuel);
            assert_eq!(station.burn_left, 0);
            assert_eq!(station.input, Some(Stack::one(365)));
        }
    }
}

#[test]
fn reignition_rounds_the_cooled_fraction_before_cooking_another_tick() {
    for (block, hot, cold, expected) in [
        (Block::Furnace, 100, 20, 62),
        (Block::SmokerWest, 50, 10, 32),
        (Block::Furnace, 100, 25, 51),
        (Block::SmokerWest, 50, 15, 21),
    ] {
        let mut station = Furnace {
            input: Some(Stack::one(365)),
            fuel: Some(Stack::one(280)),
            ..Default::default()
        };
        for _ in 0..hot + cold {
            station.tick_at(block);
        }
        assert_eq!(station.cook_ticks, hot - 2 * cold);
        station.fuel = Some(Stack::one(263));
        station.tick_at(block);
        assert_eq!(station.cook_ticks, expected);
        for _ in expected..Furnace::cook_time(block) - 1 {
            station.tick_at(block);
        }
        assert_eq!(station.output, None);
        station.tick_at(block);
        assert_eq!(station.output, Some(Stack::one(366)));
        assert_eq!(station.input, None);
    }
}

#[test]
fn an_unlit_station_cools_before_checking_for_output_room() {
    for block in [Block::Furnace, Block::SmokerWest] {
        let mut station = Furnace {
            input: Some(Stack::one(365)),
            output: Some(Stack {
                count: 64,
                ..Stack::one(366)
            }),
            cook_ticks: 40,
            ..Default::default()
        };
        station.tick_at(block);
        assert_eq!(station.cook_ticks, 38);
        station.fuel = Some(Stack::one(263));
        station.tick_at(block);
        assert_eq!(station.cook_ticks, 0);
        assert_eq!(station.fuel, Some(Stack::one(263)));
        assert_eq!(station.input, Some(Stack::one(365)));
    }
}
