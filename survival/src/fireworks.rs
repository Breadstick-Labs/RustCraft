//! A star carries its pigments and effects in the stack. Stars in the
//! same rocket share one palette and display their shapes together. A
//! repeated star still counts toward blast strength. No world-owned data
//! is needed for a dispenser, loaded crossbow or transferred stack.
use crate::Stack;
use std::io::{self, Write};

pub const STAR: u16 = 843;
pub const ROCKET: u16 = 844;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Ball = 1,
    Large = 2,
    Star = 4,
    Face = 8,
    Burst = 16,
}

impl Shape {
    const ALL: [Self; 5] = [Self::Ball, Self::Large, Self::Star, Self::Face, Self::Burst];

    fn label(self) -> &'static str {
        match self {
            Self::Ball => "Small Ball",
            Self::Large => "Large Ball",
            Self::Star => "Star",
            Self::Face => "Creeper Face",
            Self::Burst => "Burst",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Burst {
    pub colors: u16,
    pub fade: u16,
    shapes: u8,
    pub trail: bool,
    pub twinkle: bool,
}

impl Burst {
    pub fn shapes(self) -> impl Iterator<Item = Shape> {
        Shape::ALL
            .into_iter()
            .filter(move |s| self.shapes & *s as u8 != 0)
    }

    fn decode(meta: u64) -> Self {
        Self {
            colors: meta as u16,
            fade: (meta >> 16) as u16,
            shapes: (meta >> 32) as u8 & 31,
            trail: meta & (1 << 37) != 0,
            twinkle: meta & (1 << 38) != 0,
        }
    }

    fn bits(self) -> u64 {
        u64::from(self.colors)
            | u64::from(self.fade) << 16
            | u64::from(self.shapes) << 32
            | u64::from(self.trail) << 37
            | u64::from(self.twinkle) << 38
    }

    // Each star reserves one cell for gunpowder. A shape other than
    // the small ball takes another cell, as does each special effect.
    // Fading uses a second grid with one finished star and up to eight dyes.
    fn fits_stars(self, stars: u8) -> bool {
        let count = u32::from(stars);
        let effects = u32::from(self.trail) + u32::from(self.twinkle);
        let shaped = (self.shapes & !(Shape::Ball as u8)).count_ones();
        let shape_cells = if self.shapes & Shape::Ball as u8 == 0 {
            count
        } else {
            shaped
        };
        self.colors != 0
            && self.shapes != 0
            && self.shapes.count_ones() <= count
            && self.colors.count_ones() + effects + shape_cells <= count * 8
            && self.fade.count_ones() <= count * 8
    }

    pub(crate) fn read(meta: u64) -> Option<Self> {
        let b = Self::decode(meta);
        (meta == 0 || (b.bits() == meta && b.fits_stars(1))).then_some(b)
    }

    pub(crate) fn details(self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.colors != 0 {
            lines.push(
                self.shapes()
                    .map(Shape::label)
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            let list = |colors: u16| {
                (0..16)
                    .filter(|n| colors & (1 << n) != 0)
                    .map(|n| {
                        crate::labels::name(Stack::dye(n))
                            .trim_end_matches(" Dye")
                            .to_owned()
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            lines.push(list(self.colors));
            if self.fade != 0 {
                lines.push(format!("Fade to {}", list(self.fade)));
            }
            if self.trail {
                lines.push("Trail".to_owned());
            }
            if self.twinkle {
                lines.push("Twinkle".to_owned());
            }
        }
        lines
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rocket {
    pub flight: u8,
    pub stars: u8,
    pub burst: Burst,
}

impl Rocket {
    pub fn read(meta: u64) -> Option<Self> {
        let flight = (meta & 3) as u8 + 1;
        let stars = (meta >> 2 & 7) as u8;
        let burst = Burst::decode(meta >> 5);
        // One paper, one to three powder and one cell per star.
        if meta >> 44 != 0 || flight > 3 || flight + stars > 8 {
            return None;
        }
        if stars == 0 {
            if meta >> 5 != 0 {
                return None;
            }
        } else if !burst.fits_stars(stars) {
            return None;
        }
        Some(Self {
            flight,
            stars,
            burst,
        })
    }

    fn bits(self) -> u64 {
        u64::from(self.flight - 1) | u64::from(self.stars) << 2 | self.burst.bits() << 5
    }

    pub(crate) fn lifetime(self, random: u64) -> u8 {
        (1 + self.flight) * 10 + (random % 6) as u8 + ((random >> 32) % 7) as u8
    }
}

pub(crate) fn craft(slots: &[Option<Stack>; 9]) -> Option<Stack> {
    let mut powder = 0;
    let mut paper = false;
    let mut design = Burst::default();
    let mut stars = 0;
    let mut mixed = 0;
    for &s in slots.iter().flatten() {
        match s.id {
            339 if !paper => paper = true,
            289 if powder < 3 => powder += 1,
            STAR => {
                // A blank Creative star has the default dark powder color.
                mixed |= if s.meta == 0 { 1 << 32 | 1 } else { s.meta };
                stars += 1;
            }
            264 if !design.trail => design.trail = true,
            348 if !design.twinkle => design.twinkle = true,
            385 | 371 | 288 | 4320..=4326 if design.shapes == 0 => {
                design.shapes = match s.id {
                    385 => Shape::Large,
                    371 => Shape::Star,
                    288 => Shape::Burst,
                    _ => Shape::Face,
                } as u8;
            }
            _ => design.colors |= 1 << s.dye_color()?,
        }
    }
    if paper && powder > 0 && design == Burst::default() {
        let rocket = Rocket {
            flight: powder,
            stars,
            burst: Burst::decode(mixed),
        };
        return Stack::checked(ROCKET, rocket.bits(), 3);
    }
    if paper || design.colors == 0 {
        return None;
    }
    match (stars, powder) {
        (0, 1) => {
            if design.shapes == 0 {
                design.shapes = Shape::Ball as u8;
            }
        }
        (1, 0) if design.shapes == 0 && !design.trail && !design.twinkle => {
            design = Burst {
                fade: design.colors,
                ..Burst::decode(mixed)
            };
        }
        _ => return None,
    }
    Stack::checked(STAR, design.bits(), 1)
}

pub(crate) fn write_values(out: &mut impl Write, id: u16) -> io::Result<()> {
    for shape in Shape::ALL {
        let b = Burst {
            colors: 0x8824,
            fade: 0x141,
            shapes: shape as u8,
            trail: shape != Shape::Large,
            twinkle: shape == Shape::Burst,
        };
        if id == STAR {
            let s = Stack::checked(id, b.bits(), 1).expect("star");
            writeln!(
                out,
                "star {id} {} {:?}",
                s.meta,
                Burst::read(s.meta).unwrap()
            )?;
        } else {
            for flight in 1..=3 {
                let r = Rocket {
                    flight,
                    stars: 8 - flight,
                    burst: b,
                };
                let s = Stack::checked(id, r.bits(), 1).expect("rocket");
                let mut bow = Stack::one(532);
                bow.load_arrow(s);
                assert_eq!(bow.loaded_arrow(), Some(s));
                writeln!(
                    out,
                    "rocket {id} {} {} {:?}",
                    s.meta,
                    bow.meta,
                    Rocket::read(s.meta).unwrap()
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
