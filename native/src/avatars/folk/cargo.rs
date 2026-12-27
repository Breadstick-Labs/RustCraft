//! The carried shape is part of the same cached mesh in either art style.
//! Terrain tile IDs encode joints here, so use the biped palette and geometry.
use super::*;
use rustcraft_voxel::Block;

pub(super) fn carry(m: &mut Model<'_>, start: usize, block: Block) {
    use Block::*;
    // Raise both long arms together and hold them still relative to the parcel.
    let shoulder = Vec3::new(0., 64., 0.);
    let rotation = Quat::from_rotation_x(0.45);
    for v in &mut m.vertices[start..] {
        let joint = v.tile & 255;
        if joint == HIGH_SHOULDER || joint == HIGH_SHOULDER + 1 {
            v.pos = (shoulder + rotation * (Vec3::from(v.pos) - shoulder)).to_array();
            v.tile &= !255;
        }
    }
    let (base, top) = match block {
        Gravel => (0x80797e, 0xab9fa5),
        Sand => (0xd2b772, 0xfde3a4),
        RedSand => (0xbb5325, 0xe68340),
        Clay => (0x8290ad, 0xaab9d1),
        Grass => (0x91542e, 0x70a83d),
        CoarseDirt => (0x805136, 0x654228),
        Dirt => (0x855332, 0xad6a40),
        RootedDirt => (0x814322, 0xb77a4b),
        Mud => (0x3a323b, 0x594748),
        MuddyMangroveRoots => (0x4e3531, 0x724e41),
        Podzol => (0x855332, 0x633418),
        Mycelium => (0x855332, 0xaa90ab),
        MossBlock => (0x486928, 0x77a442),
        PaleMossBlock => (0x777969, 0xacb39a),
        CrimsonNylium => (0x5c302c, 0xc82552),
        WarpedNylium => (0x5c302c, 0x1ab4a2),
        Pumpkin | CarvedPumpkin => (0xe97a17, 0xf39a26),
        Cactus => (0x427733, 0x83ba4a),
        Melon => (0x739322, 0xa3c947),
        Tnt => (0xd32c20, 0xf6523b),
        _ => return sprig(m, block),
    };
    m.part([0, 30, -20], [16, 14, 16], base);
    m.part([0, 38, -20], [16, 3, 16], top);
    if block == Tnt {
        m.part([0, 31, -20], [17, 5, 17], 0xeee6da);
        for x in [-4, 0, 4] {
            m.part([x, 31, -29], [2, 3, 1], 0x312937);
        }
    } else if block == CarvedPumpkin {
        for x in [-4, 4] {
            m.part([x, 33, -28], [4, 3, 1], 0x492712);
        }
        m.part([0, 28, -28], [9, 2, 1], 0x492712);
    } else if matches!(block, Pumpkin | Melon | Cactus) {
        for x in [-5, 0, 5] {
            m.part([x, 30, -28], [2, 13, 1], top);
        }
    } else {
        for (x, y) in [(-5, 33), (4, 28), (1, 34)] {
            m.part([x, y, -28], [3, 2, 1], top);
        }
    }
}

fn sprig(m: &mut Model<'_>, block: Block) {
    use Block::*;
    let petal = match block {
        BlueOrchid | Cornflower => 0x5c9dea,
        Allium | CrimsonRoots => 0xb052d4,
        CactusFlower | PinkTulip => 0xee78b4,
        RedMushroom | CrimsonFungus | Poppy | Rose | RedTulip => 0xe6394a,
        BrownMushroom => 0x9c6142,
        WarpedFungus | WarpedRoots => 0x25baa0,
        Flower | GoldenDandelion => 0xffdb39,
        WitherRose | ClosedEyeblossom => 0x383342,
        OrangeTulip | Torchflower | OpenEyeblossom => 0xff8e22,
        _ => 0xfffbea,
    };
    m.part([0, 28, -20], [14, 2, 3], 0x598e30);
    if matches!(
        block,
        RedMushroom | BrownMushroom | WarpedFungus | CrimsonFungus
    ) {
        m.part([0, 32, -20], [4, 8, 4], 0xe5d9c5);
        m.part([0, 36, -20], [13, 4, 11], petal);
        m.part([0, 39, -20], [8, 3, 7], petal);
    } else {
        m.part([0, 33, -20], [2, 14, 2], 0x89bc43);
        for x in [-3, 3] {
            m.part([x, 31, -20], [5, 3, 3], 0x598e30);
        }
        m.part([0, 40, -20], [11, 5, 5], petal);
        m.part([0, 40, -20], [5, 11, 5], petal);
        m.part([0, 40, -23], [3, 3, 1], 0xf7ae33);
    }
}

#[test]
fn enderman_carries_the_right_mesh_in_both_styles() {
    use crate::avatars::CreatureModel;
    use rustcraft_survival::life::ActorView;
    let mut e = ActorView::staged(
        13,
        [0.; 3],
        rustcraft_survival::life::Body::Creature(rustcraft_survival::life::Creature::Enderman),
        rustcraft_survival::life::Form::Natural,
    );
    e.health = 40;
    let empty = CreatureModel::of(&e).unwrap();
    for ornate in [false, true] {
        let mut body = Vec::new();
        empty.append_with_style(&mut body, [0.; 3], ornate);
        let mut hands = 0;
        for code in 1..=u8::MAX {
            e.form = rustcraft_survival::life::Form::CarriedBlock { slot: code };
            let key = CreatureModel::of(&e).unwrap();
            if e.enderman_block().is_none() {
                assert!(key == empty);
                continue;
            }
            hands += 1;
            assert!(key != empty);
            let mut pose = Vec::new();
            key.append_with_style(&mut pose, [0.; 3], ornate);
            let cargo = &pose[body.len()..];
            assert!(!cargo.is_empty());
            assert!(cargo.iter().all(|v| v.pos[0].abs() < 0.32
                && (0.6..1.5).contains(&v.pos[1])
                && v.pos[2] < -0.32));
            assert!(pose.iter().all(|v| !matches!(v.tile & 255, 8 | 9)));
        }
        assert_eq!(hands, 46);
        e.form = rustcraft_survival::life::Form::Natural;
    }
}
