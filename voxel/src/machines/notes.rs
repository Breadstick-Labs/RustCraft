use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instrument {
    Harp,
    Bass,
    Drum,
    Snare,
    Hat,
    Bit,
    Guitar,
    Trumpet,
    ExposedTrumpet,
    WeatheredTrumpet,
    OxidizedTrumpet,
    Xylophone,
    Banjo,
    Chime,
    Flute,
    Bell,
    IronXylophone,
    CowBell,
    Didgeridoo,
    Pling,
    Imitate(HeadSound),
}

/// Heads replace the supporting material. These calls play at a fixed pitch.
/// A player head without an assigned sound still sends a vibration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadSound {
    Creeper,
    Dragon,
    Piglin,
    Player,
    Skeleton,
    WitherSkeleton,
    Zombie,
}

impl Instrument {
    const BRASS: [Self; 4] = [
        Self::Trumpet,
        Self::ExposedTrumpet,
        Self::WeatheredTrumpet,
        Self::OxidizedTrumpet,
    ];

    pub fn trumpet(self) -> Option<u8> {
        Self::BRASS
            .iter()
            .position(|&voice| self == voice)
            .map(|i| i as u8)
    }

    pub fn for_blocks(base: Block, cover: Block) -> Option<Self> {
        if cover.is_air() {
            return Some(Self::above(base));
        }
        Some(Self::Imitate(match cover.head()?.base {
            Block::CreeperHead => HeadSound::Creeper,
            Block::DragonHead => HeadSound::Dragon,
            Block::PiglinHead => HeadSound::Piglin,
            Block::PlayerHead => HeadSound::Player,
            Block::SkeletonSkull => HeadSound::Skeleton,
            Block::WitherSkeletonSkull => HeadSound::WitherSkeleton,
            Block::ZombieHead => HeadSound::Zombie,
            _ => return None,
        }))
    }

    pub fn above(block: Block) -> Self {
        if matches!(block.launch_id(), 221 | 226..=229 | 254 | 4163..=4170 | 4309..=4316) {
            return Self::Harp;
        }
        if let Some(copper) = block.copper() {
            return copper
                .finish
                .map_or(Self::Drum, |p| Self::BRASS[usize::from(p.stage)]);
        }
        // Wooden and masonry slabs share their launch IDs.
        if matches!(block.launch_id(), 138 | 141 | 4285 | 4289 | 4290)
            || block.slab().is_some_and(|s| s.lower == Block::WoodenSlab)
        {
            return Self::Bass;
        }
        if block.is_quarry() {
            return match block {
                Block::RedSand => Self::Snare,
                Block::SmoothQuartz => Self::Harp,
                _ if block.launch_id() == 178 => Self::Harp,
                _ => Self::Drum,
            };
        }
        match block.launch_id() {
            5
            | 17
            | 236
            | 237
            | 151..=153
            | 25
            | 47
            | 4327
            | 4354..=4366
            | 53
            | 54
            | 4250
            | 58
            | 4300
            | 63..=65
            | 68
            | 72
            | 84..=85
            | 96
            | 99
            | 100
            | 107
            | 204
            | 205
            | 212
            | 213
            | 4246
            | 4247
            | 4257..=4272
            | 4291..=4293
            | 4303 => Self::Bass,
            41 => Self::Bell,
            42 => Self::IronXylophone,
            82 => Self::Flute,
            86 => Self::Didgeridoo,
            88 => Self::CowBell,
            89 => Self::Pling,
            144 => Self::Bit,
            35 | 147 | 148 => Self::Guitar,
            12 | 13 | 252 | 4317 | 4335 | 4336 => Self::Snare,
            20 | 102 | 160 | 253 | 4114 | 4227 | 4380 | 4381 => Self::Hat,
            1
            | 4286
            | 4377
            | 4384
            | 4
            | 7
            | 14..=16
            | 21..=24
            | 43..=45
            | 48
            | 49
            | 4223
            | 4226
            | 52
            | 4318
            | 4319
            | 56
            | 61
            | 62
            | 4294
            | 4295
            | 67
            | 73
            | 74
            | 87
            | 98
            | 108
            | 109
            | 112..=114
            | 116
            | 120
            | 121
            | 128..=137
            | 140
            | 142
            | 143
            | 149
            | 150
            | 145
            | 146
            | 159
            | 172
            | 216
            | 235
            | 243..=246
            | 251
            | 4096
            | 4101
            | 4102
            | 4104..=4113
            | 4115..=4151
            | 4153
            | 4217..=4222
            | 4230
            | 4248
            | 4249
            | 4251
            | 4252
            | 4307 => Self::Drum,
            4097 => Self::Xylophone,
            4099 => Self::Banjo,
            4154..=4158 | 4171 | 4385 | 4387 | 4388 => Self::Chime,
            217 if block.variant() >= 5 => Self::Drum,
            _ => Self::Harp,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub tick: u64,
    pub at: Cell,
    pub pitch: u8,
    pub instrument: Instrument,
}

impl Note {
    pub const WINDOW: u64 = 10;
    pub const RADIUS: f32 = 48.;

    /// Share the same sphere, clock and listener budget on the host and
    /// both clients. A burst in another room must not silence a new tap.
    /// Newest first, with distance attenuation relative to the block center.
    pub fn audible(
        notes: &[Self],
        now: u64,
        feet: [f32; 3],
    ) -> impl Iterator<Item = (Self, f32)> + '_ {
        notes
            .iter()
            .rev()
            .filter_map(move |&note| {
                if now.wrapping_sub(note.tick) >= Self::WINDOW {
                    return None;
                }
                let d2 = feet
                    .into_iter()
                    .zip(note.at)
                    .map(|(a, b)| (a - (b as f32 + 0.5)).powi(2))
                    .sum::<f32>();
                (d2 < Self::RADIUS * Self::RADIUS).then(|| (note, 1. - d2.sqrt() / Self::RADIUS))
            })
            .take(128)
    }
}

impl Machines {
    pub fn note_pitch(&self, p: Cell) -> u8 {
        self.nodes
            .get(&p)
            .filter(|n| n.id == 25)
            .map_or(0, |n| n.setting % 25)
    }

    /// Return the tuned pitch to the caller. Player actions can play it
    /// immediately without waiting for (or flushing) the next circuit step.
    pub fn tune_note(&mut self, w: &mut World, p: Cell) -> Option<u8> {
        if read(w, p) != Block::NoteBlock {
            return None;
        }
        if self.nodes.get(&p).is_none_or(|n| n.id != 25) {
            self.edit(w, p, [0.; 3], [0, -1, 0]);
        }
        let pitch = (self.note_pitch(p) + 1) % 25;
        self.nodes.get_mut(&p)?.setting = pitch;
        self.wake(p);
        Some(pitch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;

    #[test]
    fn a_support_or_a_head_selects_one_instrument_without_changing_tuning() {
        for (block, expected) in [
            (Clay, Instrument::Flute),
            (GoldBlock, Instrument::Bell),
            (PackedIce, Instrument::Chime),
            (BoneBlock, Instrument::Xylophone),
            (IronBlock, Instrument::IronXylophone),
            (SoulSand, Instrument::CowBell),
            (Pumpkin, Instrument::Didgeridoo),
            (EmeraldBlock, Instrument::Bit),
            (HayBlock, Instrument::Banjo),
            (Glowstone, Instrument::Pling),
            (Wool, Instrument::Guitar),
            (Glass, Instrument::Hat),
            (Sand, Instrument::Snare),
            (Stone, Instrument::Drum),
            (Planks, Instrument::Bass),
            (Dirt, Instrument::Harp),
            (ZombieHead, Instrument::Harp),
        ] {
            for air in [Air, CaveAir, VoidAir] {
                assert_eq!(
                    Instrument::for_blocks(block, air),
                    Some(expected),
                    "{block:?}"
                );
            }
            assert_eq!(Instrument::for_blocks(block, Glass), None);
        }
        for (base, sound) in [
            (CreeperHead, HeadSound::Creeper),
            (DragonHead, HeadSound::Dragon),
            (PiglinHead, HeadSound::Piglin),
            (PlayerHead, HeadSound::Player),
            (SkeletonSkull, HeadSound::Skeleton),
            (WitherSkeletonSkull, HeadSound::WitherSkeleton),
            (ZombieHead, HeadSound::Zombie),
        ] {
            for powered in [false, true] {
                for wall in [false, true] {
                    for yaw in 0..16 {
                        if let Some(cover) = base.head_pose(yaw, wall, powered) {
                            assert_eq!(
                                Instrument::for_blocks(Clay, cover),
                                Some(Instrument::Imitate(sound))
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn material_variants_select_the_expected_family() {
        for base in [
            WoodenSlab,
            DoubleWoodenSlab,
            BrownMushroomBlock,
            RedMushroomBlock,
            WoodStairsWest,
        ] {
            assert_eq!(Instrument::above(base), Instrument::Bass);
        }
        for base in [
            DoubleStoneBrickSlab,
            Spawner,
            NetherFence,
            NetherStairs,
            NetherStairsEast,
            EnchantingTable,
            EndPortalFrame,
        ] {
            assert_eq!(Instrument::above(base), Instrument::Drum);
        }
        assert_eq!(Instrument::above(Air), Instrument::Harp);
        for mask in 0..8 {
            let stand = Block::brewing_stand(mask).unwrap();
            assert_eq!(Instrument::above(stand), Instrument::Harp);
        }
        assert_eq!(Instrument::above(GlassPane), Instrument::Hat);
        assert_eq!(Instrument::above(Gravel), Instrument::Snare);
    }

    #[test]
    fn the_listeners_budget_keeps_the_latest_nearby_notes() {
        let mut bank: Vec<_> = (0..256)
            .map(|i| Note {
                at: [i % 16, 116, i / 16],
                tick: 1,
                pitch: 0,
                instrument: Instrument::Harp,
            })
            .collect();
        bank.push(Note {
            at: [0, 116, -1],
            tick: 2,
            pitch: 12,
            instrument: Instrument::Bass,
        });
        bank.push(Note {
            at: [34, 116, 34],
            tick: 2,
            ..bank[0]
        });
        let nearby: Vec<_> = Note::audible(&bank, 2, [0.5, 116.5, 0.5])
            .map(|(n, _)| n)
            .collect();
        assert_eq!(nearby.len(), 128);
        assert!(
            nearby
                .iter()
                .copied()
                .eq(bank[129..257].iter().rev().copied())
        );
    }
}

#[test]
fn reef_note_instruments_follow_the_java_material_groups() {
    for &block in Block::ALL.iter().filter(|b| b.coral().is_some()) {
        let drum = block.launch_id() == 216 || block.launch_id() == 217 && block.variant() >= 5;
        assert_eq!(
            Instrument::above(block),
            if drum {
                Instrument::Drum
            } else {
                Instrument::Harp
            },
            "{block:?}"
        );
    }
}
