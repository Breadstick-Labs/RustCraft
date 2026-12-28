use super::*;
use std::collections::BTreeSet;

#[test]
fn stored_choices_keep_their_meaning_outside_the_palette() {
    let mut bytes = Vec::new();
    write_values(&mut bytes).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let rows: BTreeSet<_> = text.lines().collect();
    // Independent fixtures. Never obtain the expected meaning from the
    // current codec, even if it round-trips a changed table perfectly.
    for row in [
        "stew 682 11 Regeneration 140 0 0 11",
        "stew 682 13 Wither 140 0 0 13",
        "trim 310 16492674416640 729 560 0 560 0 34102 310 560 0",
        "trim 310 25288767438848 729 265 0 265 0 35126 310 265 0",
        "work 310 1082331758592 6 7",
        "bolt 532 524288 262 0 262 0",
        "bolt 532 1048576 582 0 582 0",
        "pot 1 4328 4097 [680, 336, 336, 336] [680, 336, 336, 336]",
        "pot 6 4328 1048582 [696, 336, 336, 336] [696, 336, 336, 336]",
        "map 358 1 1 None",
        "map 358 65537 1 Some(Overworld)",
        "bound 692 1099510492313200758 [-17, -35, 149] Nether",
        "horn 704 0 Ponder Ponder 0",
        "fish 521 2 521 2 3 1 salmon Small",
        "fish 519 3072 519 3072 3 255 tropical Clayfish 15 15",
        "sulfur 523 426019 5 35 4 Wool 5",
        "payload 236 5523 apiary 172 overworld 43 3 2",
        "payload 524 4503600357179400 library 174 end 43 8",
        "pond 524 132 4 1 14",
        // The two adults have the same appearance. Their breeding and
        // hunting clocks still have different meanings after a restart.
        "amphibian 524 137447342080044 axolotl 0 4 9 0 0 1000 2000 524 137447342080044 4503600357179436 44 174",
        "amphibian 524 2415248015404 axolotl 0 4 9 0 0 1200 35 524 2415248015404 4503600357179436 44 174",
        "amphibian 524 7266308 axolotl 1 4 14 0 1 0 0 524 7266308 4503600360251396 3072004 174",
        "amphibian 525 3071912 frog 1 0 1 23999 0 0 0 525 3071912 4503600360251304 3071912 174",
        "payload 524 9007199249424296 library 1073741822 end 268435455 3071912",
        "payload 4337 9007199254740990 shulker 9007199254740990 end 2251799813685247",
        "hive 236 5597 5 3 5 3",
        "target [0, 319, 0] 1099511660544001535 [0, 319, 0] End",
        "sheet 65535 262143 65535 Some(End)",
        "paint 703 16777216 137438953535 [255, 255, 255] 63",
        "value 351 15 bone_meal 0",
        "value 4390 0 default_light 0",
        "value 4390 1 light 0",
    ] {
        assert!(rows.contains(row), "lost saved mapping {row}");
    }
    for (prefix, count) in [
        ("stew ", 36),
        ("trim ", 29 * 11),
        ("bolt ", 51),
        ("pot ", 2 * 4 * 10),
        ("fish ", 12 * 16 * 16 + 5),
        ("horn ", 8),
        ("map ", 5),
    ] {
        assert_eq!(
            rows.iter().filter(|s| s.starts_with(prefix)).count(),
            count,
            "{prefix}"
        );
    }
}

#[test]
fn a_worn_helmet_keeps_damage_and_material_in_separate_fields() {
    let gear = Stack::checked(310, 16492674416705, 1).unwrap();
    assert_eq!(gear.damage(), 65);
    assert_eq!(gear.worn_appearance(), 34102);
    let (piece, material) = trim::worn_piece(34102);
    assert_eq!(piece, 310);
    assert_eq!(material.unwrap().material(), Stack::one(560));
    assert_eq!(gear.with_trim(Stack::one(560)), None);
    let changed = gear.with_trim(Stack::one(265)).unwrap();
    assert_eq!((changed.meta, changed.damage()), (25288767438913, 65));
    assert_eq!(changed.worn_appearance(), 35126);
}
