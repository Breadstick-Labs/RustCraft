//! Reef varieties. The shape selects the first or second set of six
//! patterns. Both colors use the same order as wool, including black.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Pattern {
    #[default]
    Kob,
    Sunstreak,
    Snooper,
    Dasher,
    Brinely,
    Spotty,
    Flopper,
    Stripey,
    Glitter,
    Blockfish,
    Betty,
    Clayfish,
}

impl Pattern {
    pub const ALL: [Self; 12] = [
        Self::Kob,
        Self::Sunstreak,
        Self::Snooper,
        Self::Dasher,
        Self::Brinely,
        Self::Spotty,
        Self::Flopper,
        Self::Stripey,
        Self::Glitter,
        Self::Blockfish,
        Self::Betty,
        Self::Clayfish,
    ];
    pub const fn large(self) -> bool {
        self as u8 >= 6
    }
}

pub const COLORS: [&str; 16] = [
    "White",
    "Orange",
    "Magenta",
    "Light Blue",
    "Yellow",
    "Lime",
    "Pink",
    "Gray",
    "Light Gray",
    "Cyan",
    "Purple",
    "Blue",
    "Brown",
    "Green",
    "Red",
    "Black",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tropical {
    pub pattern: Pattern,
    pub colors: u8,
}

const fn paint(pattern: Pattern, base: u8, detail: u8) -> Tropical {
    Tropical {
        pattern,
        colors: base | detail << 4,
    }
}

impl Tropical {
    pub fn new(pattern: Pattern, base: u8, detail: u8) -> Option<Self> {
        (base < 16 && detail < 16).then(|| paint(pattern, base, detail))
    }

    pub fn base(self) -> u8 {
        self.colors & 15
    }
    pub fn detail(self) -> u8 {
        self.colors >> 4
    }
    pub fn name(self) -> Option<&'static str> {
        PRESETS
            .iter()
            .find(|(_, style)| *style == self)
            .map(|p| p.0)
    }
    pub fn label(self) -> String {
        if let Some(name) = self.name() {
            return name.to_owned();
        }
        let base = COLORS[self.base() as usize];
        let second = COLORS[self.detail() as usize];
        if base == second {
            format!("{base} {:?}", self.pattern)
        } else {
            format!("{base}–{second} {:?}", self.pattern)
        }
    }

    // A dense, stable code for inventories. Zero is reserved for an
    // unassigned bucket, so even a white-on-white Kob has an identity.
    pub fn code(self) -> u16 {
        ((self.pattern as u16) << 8 | u16::from(self.colors)) + 1
    }

    pub fn from_code(code: u16) -> Option<Self> {
        let raw = code.checked_sub(1)?;
        Some(Self {
            pattern: *Pattern::ALL.get(usize::from(raw >> 8))?,
            colors: raw as u8,
        })
    }

    pub(crate) fn school(roll: u64) -> Self {
        if roll.is_multiple_of(10) {
            Self {
                pattern: Pattern::ALL[((roll >> 8) % 12) as usize],
                colors: (roll >> 24) as u8,
            }
        } else {
            PRESETS[((roll >> 8) % PRESETS.len() as u64) as usize].1
        }
    }
}

pub const PRESETS: [(&str, Tropical); 22] = {
    use Pattern::*;
    [
        ("Clownfish", paint(Kob, 1, 0)),
        ("Triggerfish", paint(Sunstreak, 7, 0)),
        ("Tomato Clownfish", paint(Kob, 14, 0)),
        ("Red Snapper", paint(Blockfish, 14, 0)),
        ("Red Cichlid", paint(Betty, 14, 0)),
        ("Ornate Butterflyfish", paint(Clayfish, 0, 1)),
        ("Queen Angelfish", paint(Brinely, 5, 3)),
        ("Cotton Candy Betta", paint(Spotty, 6, 3)),
        ("Threadfin", paint(Flopper, 0, 4)),
        ("Goatfish", paint(Spotty, 0, 4)),
        ("Yellow Tang", paint(Flopper, 4, 4)),
        ("Yellowtail Parrotfish", paint(Dasher, 9, 4)),
        ("Dottyback", paint(Blockfish, 10, 4)),
        ("Parrotfish", paint(Dasher, 9, 6)),
        ("Moorish Idol", paint(Glitter, 0, 7)),
        ("Butterflyfish", paint(Clayfish, 0, 7)),
        ("Anemone", paint(Stripey, 1, 7)),
        ("Black Tang", paint(Flopper, 7, 7)),
        ("Cichlid", paint(Sunstreak, 11, 7)),
        ("Blue Tang", paint(Flopper, 7, 11)),
        ("Emperor Red Snapper", paint(Clayfish, 0, 14)),
        ("Red Lipped Blenny", paint(Snooper, 7, 14)),
    ]
};
