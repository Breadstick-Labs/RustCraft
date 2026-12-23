use rustcraft_survival::{
    CraftGrid, ItemSet, Slot, Stack, creative, harvest,
    life::{Aim, Body, Command, Explorer, Life, Station},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, Block::*, World, lighting, shape};

const P: [i32; 3] = [15, 116, 0];
const FACES: [[i32; 3]; 4] = [[15, 116, -1], [16, 116, 0], [15, 116, 1], [14, 116, 0]];
fn aim(hit: [i32; 3], adj: [i32; 3]) -> Aim {
    Aim {
        feet: [15.5, 116., -2.5],
        direction: [0., -0.3, 1.],
        slot: 0,
        hit: Some((hit, adj)),
        can_place: true,
    }
}

#[test]
fn gourds_distinguish_state_direction_from_portable_stacks() {
    for (stem, id, seed) in [(MelonStem, 4273, 362), (PumpkinStem, 4274, 361)] {
        assert!(!Stack::one(id).valid());
        assert_eq!(Block::from_item(id, 0), None);
        assert_eq!(placement::block(Stack::one(seed)), Some(stem));
        for turn in 0..4 {
            let b = stem.attached_stem(turn);
            assert_eq!(b.launch_id(), id);
            assert_eq!(b.plant_turn(), Some(turn));
            assert_eq!(placement::pick(b), Some(Stack::one(seed)));
            assert_eq!(lighting::opacity(b), 0);
            assert!(shape::at(b, [Air; 4], true).parts().is_empty());
            assert_eq!(shape::at(b, [Air; 4], false).parts().len(), 1);
            assert_eq!(harvest(id, 0, false, true).unwrap().ticks, 1);
        }
    }
    let carved = Stack::one(4256);
    assert!(carved.valid());
    assert_eq!(placement::block(carved), Some(CarvedPumpkin));
    assert!(!ItemSet::Chest.allows(carved));
    assert!(!Stack { meta: 1, ..carved }.valid());
    assert_eq!(placement::block(Stack::one(86)), Some(Pumpkin));
    assert!(
        creative::search("").any(
            |(i, s, _)| s.id == 4256 && creative::key(usize::from(i)) == Some("carved_pumpkin")
        )
    );
    assert_eq!(harvest(4256, 0, false, true).unwrap().drop, Some(carved));
    assert!(
        harvest(4256, 258, false, true).unwrap().ticks
            < harvest(4256, 0, false, true).unwrap().ticks
    );
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(carved);
    grid.slots[3] = Some(Stack::one(50));
    assert_eq!(grid.result(true), Some(Stack::one(91)));
}

#[test]
fn gourds_shearing_detaches_once_faces_the_cut_and_drops_four_seeds() {
    for (turn, face) in FACES
        .into_iter()
        .chain([[15, 117, 0], [15, 115, 0]])
        .enumerate()
    {
        let mut w = World::new(25);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let stem = [14, 116, 0];
        w.set(14, 115, 0, Farmland);
        w.set(14, 116, 0, PumpkinStem);
        l.change(&mut w, P, Pumpkin);
        assert_eq!(w.get(14, 116, 0), AttachedPumpkinStemEast);
        a.pack.items.belt[0] = Some(Stack::one(359));
        let action = aim(P, face);
        a.item_set = ItemSet::Chest;
        l.act(&mut w, &mut a, action, false, Some(Command::Use));
        assert_eq!(w.get(15, 116, 0), Pumpkin);
        a.item_set = ItemSet::Current;
        let creative = turn == 5;
        if creative {
            a.mode = Mode::Creative;
        }
        assert_eq!(
            l.act(&mut w, &mut a, action, false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(w.get(stem[0], stem[1], stem[2]), PumpkinStem);
        let carved = Block::carved_pumpkin(if turn < 4 { turn as u8 } else { 0 });
        assert_eq!(w.get(15, 116, 0), carved);
        assert_eq!(placement::pick(carved), Some(Stack::one(4256)));
        l.act(&mut w, &mut a, action, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), u16::from(!creative));
        let drops: Vec<_> = l
            .entities
            .iter()
            .filter_map(|e| {
                if let Body::Drop(s) = e.body {
                    Some(s)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            drops,
            [Stack {
                count: 4,
                ..Stack::one(361)
            }]
        );
    }
}

#[test]
fn gourds_one_head_slot_preserves_the_rest_and_grants_no_armor() {
    let mut w = World::new(25);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.station = Station::Pack;
    let one = Stack::one(4256);
    a.pack.items.belt[0] = Some(Stack { count: 64, ..one });
    let action = aim(P, FACES[0]);
    l.act(
        &mut w,
        &mut a,
        action,
        false,
        Some(Command::QuickMove(Slot::Belt(0))),
    );
    assert_eq!(a.gear.armor[0], Some(one));
    assert_eq!(a.gear.armor_points(), 0);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 63);
    l.act(
        &mut w,
        &mut a,
        action,
        false,
        Some(Command::SwapBelt(Slot::Armor(0), 0)),
    );
    assert_eq!(a.gear.armor[0], Some(one));
    assert_eq!(a.pack.items.belt[0].unwrap().count, 63);
    let mut click = |slot| {
        l.act(
            &mut w,
            &mut a,
            action,
            false,
            Some(Command::Click(slot, false)),
        );
    };
    click(Slot::Armor(0));
    click(Slot::Belt(0));
    click(Slot::Belt(0));
    click(Slot::Armor(1));
    click(Slot::Armor(0));
    assert_eq!(a.gear.armor, [Some(one), None, None, None]);
    assert_eq!(a.pack.cursor.unwrap().count, 63);
}

#[test]
fn gourds_plain_pumpkins_and_carved_faces_remain_distinct_on_reload() {
    let mut w = World::new(25);
    w.set(15, 116, 0, Pumpkin);
    w.set(16, 116, 0, CarvedPumpkinEast);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    assert_eq!(w.get(15, 116, 0), Pumpkin);
    assert_eq!(placement::pick(w.get(15, 116, 0)), Some(Stack::one(86)));
    assert_eq!(w.get(16, 116, 0), CarvedPumpkinEast);
    assert_eq!(placement::pick(w.get(16, 116, 0)), Some(Stack::one(4256)));
}

#[test]
fn gourds_carved_placement_faces_the_player_and_completes_a_snow_golem() {
    for (turn, face) in FACES.into_iter().enumerate() {
        let mut w = World::new(25);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut action = aim([15, 115, 0], P);
        action.direction = std::array::from_fn(|i| (P[i] - face[i]) as f32);
        w.set(15, 115, 0, Stone);
        a.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(4256)
        });
        l.act(&mut w, &mut a, action, false, Some(Command::Use));
        assert_eq!(w.get(15, 116, 0), Block::carved_pumpkin(turn as u8));
        w.set(15, 116, 0, Air);
        w.set(15, 115, 0, Snow);
        w.set(15, 114, 0, Snow);
        l.act(&mut w, &mut a, action, false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        assert!(l.entities.iter().any(|e| matches!(
            e.body,
            Body::Creature(rustcraft_survival::life::Creature::SnowGolem)
        )));
    }
}
