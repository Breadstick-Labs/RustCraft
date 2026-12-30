//! Painted 16px faces in the item sheet. World objects
//! sample these directly, so a painting costs one quad at any distance.
use crate::terrain::{BRIGHT, Vertex};

const TOP: u32 = super::particles::END;
pub(super) const END: u32 = TOP + 32;

pub(super) fn install(sheet: &mut image::RgbaImage) {
    // The last fourteen cells between spawn eggs and coral (slots 738..752).
    let flight = image::load_from_memory(include_bytes!("../../assets/classic/flight.png"))
        .expect("built-in projectile surfaces")
        .into_rgba8();
    assert_eq!(flight.dimensions(), (14 * 16, 16));
    image::imageops::replace(sheet, &flight, FLIGHT_X.into(), FLIGHT_Y.into());
    let panels = image::load_from_memory(include_bytes!("../../assets/classic/panels.png"))
        .expect("built-in canvas and equipment art")
        .into_rgba8();
    assert_eq!(panels.dimensions(), (sheet.width(), END - TOP));
    image::imageops::replace(sheet, &panels, 0, i64::from(TOP));
}

const FLIGHT_X: u32 = 2 * 16;
const FLIGHT_Y: u32 = 46 * 16;

#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum Flight {
    Cinder,
    Flare,
    Dragon,
    Skull,
    Temple,
    Crown,
    BlueSkull,
    BlueTemple,
    BlueCrown,
    Wind,
    Foam,
    Frost,
    Jade,
    Fang,
}

impl Flight {
    pub(crate) fn ink(self, [u, v]: [f32; 2]) -> [f32; 3] {
        let light = match self {
            Self::Cinder | Self::Flare | Self::Dragon | Self::Wind => 2.,
            _ => 1.,
        };
        let x = FLIGHT_X as f32 + f32::from(self as u8) * 16.;
        [
            x + u.clamp(0.01, 15.99),
            FLIGHT_Y as f32 + v.clamp(0.01, 15.99),
            light,
        ]
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Panel {
    Painting(u8),
    Cart,
    Lining,
    Cut,
    Bamboo,
    Crystal,
}

impl Panel {
    pub(crate) fn map(self, vertex: &mut Vertex, [u, v]: [f32; 2]) {
        let index = match self {
            Self::Painting(n) => n % 26,
            Self::Cart => 26,
            Self::Lining => 27,
            Self::Cut => 28,
            Self::Bamboo => 29,
            Self::Crystal => 30,
        };
        let x = f32::from(index % 16) * 16.;
        let y = TOP as f32 + f32::from(index / 16) * 16.;
        vertex.tile = 480 | BRIGHT;
        vertex.color = [x + u.clamp(0.01, 15.99), y + v.clamp(0.01, 15.99), 1.];
    }
}

#[test]
fn pictures_are_distinct_and_do_not_share_item_addresses() {
    use super::{sprite_item, sprite_origin, sprite_sheet};
    use rustcraft_survival::Stack;
    let sheet = sprite_sheet();
    for item in rustcraft_survival::ITEMS
        .iter()
        .filter(|i| sprite_item(i.id))
    {
        assert!(sprite_origin(Stack::one(item.id))[1] < super::particles::TOP);
    }
    let mut pictures = std::collections::HashSet::new();
    for i in 0..14 {
        let image =
            image::imageops::crop_imm(sheet, FLIGHT_X + 16 * i, FLIGHT_Y, 16, 16).to_image();
        assert!(image.pixels().all(|p| p[3] == 255));
        assert!(pictures.insert(image.into_raw()));
    }
    for motif in 0..26 {
        let mut vertex = Vertex {
            pos: [0.; 3],
            tile: 0,
            color: [0.; 3],
        };
        Panel::Painting(motif).map(&mut vertex, [0., 0.]);
        let [x, y, _] = vertex.color.map(|v| v as u32);
        let image = image::imageops::crop_imm(sheet, x, y, 16, 16).to_image();
        assert!(image.pixels().all(|p| p[3] == 255));
        assert!(pictures.insert(image.into_raw()));
    }
}
