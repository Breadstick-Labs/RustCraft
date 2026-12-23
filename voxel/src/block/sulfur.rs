use crate::{Block, ChunkPos, World};

impl Block {
    pub const fn spike_profile(self) -> Option<(bool, u8)> {
        if self.launch_id() == 4249 {
            self.sulfur_spike()
        } else if self.launch_id() == 4388 {
            self.icicle()
        } else {
            self.pointed_dripstone()
        }
    }

    pub const fn spike_pose(self, hanging: bool, thickness: u8, wet: bool) -> Self {
        match self.launch_id() {
            4249 => Self::spike(hanging, thickness, wet),
            4388 => Self::icicle_pose(hanging, thickness, wet),
            4252 => Self::dripstone(hanging, thickness, wet),
            _ => panic!("expected a spike"),
        }
    }

    /// (hanging, thickness). In palette order the profiles are tip, joined
    /// tip, frustum, middle and base. The portable item has no pose bits.
    pub const fn sulfur_spike(self) -> Option<(bool, u8)> {
        if self.launch_id() != 4249 {
            return None;
        }
        let i = (self.state_id() - Self::SulfurSpike.state_id()) % 10;
        Some((i >= 5, (i % 5) as u8))
    }

    pub const fn spike(hanging: bool, thickness: u8, wet: bool) -> Self {
        assert!(thickness < 5);
        Self::ALL[Self::SulfurSpike as usize
            + thickness as usize
            + 5 * hanging as usize
            + 10 * wet as usize]
    }

    // Open hatches and doors still have collision panels. Plants without
    // collision can occupy either the water source or the space above it.
    fn passes_sulfur(self) -> bool {
        self.is_air()
            || self.is_water()
            || crate::shape::at(self, [Self::Air; 4], true)
                .parts()
                .is_empty()
    }

    fn spring_source(self) -> bool {
        self.water_material() == Self::Water && self.passes_sulfur()
    }

    fn plume_space(self) -> bool {
        !self.water_material().is_fluid() && self.passes_sulfur()
    }
}

impl World {
    /// Top source Y and unobstructed plume height. A blocked, deep or
    /// flowing column has no gas surface. Only the two hot phases lift.
    pub fn sulfur_spring(&self, p @ [x, y, z]: [i32; 3]) -> Option<(i32, i32)> {
        let base = self.loaded_block(p)?;
        if base.launch_id() != 4248 || !self.loaded_block([x, y + 1, z])?.spring_source() {
            return None;
        }
        for depth in 1..=4 {
            let top = y + depth;
            let above = self.loaded_block([x, top + 1, z])?;
            if above.spring_source() {
                continue;
            }
            if !above.plume_space() {
                return None;
            }
            let mut height = 0;
            // A heat source can be removed between world ticks.
            let hot = match base {
                Block::ContinuousPotentSulfur => self.loaded_block([x, y - 1, z])? == Block::Lava,
                Block::EruptingPotentSulfur => {
                    self.loaded_block([x, y - 1, z])? == Block::MagmaBlock
                }
                _ => false,
            };
            if hot {
                while height < 5 * depth
                    && self.loaded_block([x, top + height + 1, z])?.plume_space()
                {
                    height += 1;
                }
            }
            return Some((top, height));
        }
        None
    }

    /// Test the body's entire footprint, including bodies straddling a
    /// column edge. Queries never load terrain or depend on a visual effect.
    fn springs_near(&self, [x, _, z]: [f32; 3], reach: f32) -> impl Iterator<Item = [i32; 3]> + '_ {
        let lo = ChunkPos::at((x - reach).floor() as i32, (z - reach).floor() as i32);
        let hi = ChunkPos::at((x + reach).floor() as i32, (z + reach).floor() as i32);
        (lo.x..=hi.x)
            .flat_map(move |cx| (lo.z..=hi.z).map(move |cz| ChunkPos { x: cx, z: cz }))
            .filter_map(|pos| self.loaded(pos).map(|c| (pos, c)))
            .flat_map(|(pos, c)| c.potent_sulfur(pos))
            .filter(move |&[i, _, k]| {
                (i as f32 + 0.5 - x).abs() < reach + 0.5 && (k as f32 + 0.5 - z).abs() < reach + 0.5
            })
    }

    pub fn geyser_top(&self, feet: [f32; 3], radius: f32, height: f32) -> Option<i32> {
        self.springs_near(feet, radius)
            .filter_map(|p| {
                let (surface, plume) = self.sulfur_spring(p)?;
                let top = surface + 1 + plume;
                (plume > 0 && feet[1] < top as f32 && feet[1] + height > (p[1] + 1) as f32)
                    .then_some(top)
            })
            .max()
    }

    pub fn sulfur_gas(&self, feet @ [x, y, z]: [f32; 3], radius: f32, height: f32) -> bool {
        self.springs_near(feet, radius + 3.).any(|p| {
            let Some((surface, _)) = self.sulfur_spring(p) else {
                return false;
            };
            if y >= (surface + 1) as f32 || y + height <= surface as f32 {
                return false;
            }
            for dx in -3..=3 {
                for dz in -3..=3 {
                    let (i, k) = (p[0] + dx, p[2] + dz);
                    if dx * dx + dz * dz <= 9
                        && (i as f32 + 0.5 - x).abs() < radius + 0.5
                        && (k as f32 + 0.5 - z).abs() < radius + 0.5
                        && self
                            .loaded_block([i, surface, k])
                            .is_some_and(Block::spring_source)
                        && self
                            .loaded_block([i, surface + 1, k])
                            .is_some_and(Block::plume_space)
                    {
                        return true;
                    }
                }
            }
            false
        })
    }
}
