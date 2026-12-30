//! Chipped clay, keys, upgrade and armor templates in that order. Each
//! sherd keeps the same drawing as its face on a decorated pot.
use super::{Sheet, Sprite};
use crate::textures::earthen::{SHERDS, sherd_motif};

pub(super) static RELICS: Sheet =
    Sheet::new(include_bytes!("../../../assets/classic/relics.png"), 11, 4);

pub(super) fn draw(c: &mut Sprite, id: u16) {
    let index = SHERDS
        .iter()
        .position(|&item| item == id)
        .expect("pottery sherd");
    c.cutout(&RELICS, index as u32);
    let ink = [
        [67, 33, 38],
        [98, 44, 35],
        [129, 57, 41],
        [182, 87, 53],
        [191, 99, 65],
        [221, 141, 94],
        [255, 210, 138],
    ];
    c.stamp([3, 4], &sherd_motif(id), &ink);
}

#[test]
fn sherds_carry_the_pot_motif_in_their_inventory_and_hand_sprite() {
    use crate::item_art::{sprite_origin, sprite_sheet};
    use crate::textures::earthen::sherd_motif;
    use rustcraft_survival::Stack;

    let mut masks = std::collections::HashSet::new();
    let mut cuts = std::collections::HashSet::new();
    for id in SHERDS {
        let [u, v] = sprite_origin(Stack::one(id));
        let tile = match id {
            680 | 681 => 991 + u32::from(id - 680),
            693..=699 => 1010 + u32::from(id - 693),
            _ => 1024 + u32::from(id - 730),
        };
        assert_eq!(v + u / 16, tile);
        let silhouette = std::array::from_fn::<_, 256, _>(|i| {
            sprite_sheet()[(u + i as u32 % 16, v + i as u32 / 16)][3] != 0
        });
        assert!(cuts.insert(silhouette), "shard {id}");

        let motif = sherd_motif(id);
        assert!(masks.insert(motif.map(|row| row.map(|key| key != b'.'))));
        for (y, row) in motif.into_iter().enumerate() {
            for (x, &key) in row.iter().enumerate() {
                let actual = sprite_sheet()[(u + 3 + x as u32, v + 4 + y as u32)].0;
                let ink = match key {
                    b'0' => [67, 33, 38, 255],
                    b'1' => [98, 44, 35, 255],
                    b'5' => [221, 141, 94, 255],
                    b'6' => [255, 210, 138, 255],
                    _ => continue,
                };
                assert_eq!(actual, ink, "sherd {id} at {x},{y}");
            }
        }
    }
}
