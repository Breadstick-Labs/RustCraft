use super::*;
use crate::ItemSet;

const SITE: Cell = [8, 116, 8];
const AIM: Aim = Aim {
    feet: [8.5, 116., 9.5],
    direction: [0., -0.6, -0.8],
    slot: 0,
    hit: Some((SITE, [8, 117, 8])),
    can_place: false,
};

fn open(block: Block, inputs: &[Stack]) -> (Life, World, Explorer) {
    let mut w = World::new(77);
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(8, 115, 8, Block::Stone);
    w.set(8, 116, 8, block);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(matches!(a.station, Station::Workshop(SITE, _)));
    for (i, &s) in inputs.iter().enumerate() {
        a.pack.items.belt[1] = Some(s);
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(Command::QuickMove(Slot::Belt(1))),
        );
        assert_eq!(a.pack.grid.slots[i], Some(s));
    }
    (l, w, a)
}

fn blade(damage: u64, sharpness: u64) -> Stack {
    Stack {
        meta: (sharpness << 34) | damage,
        ..Stack::one(276)
    }
}

#[test]
fn anvil_requires_payment_and_a_destination_and_guards_the_result() {
    let sword = blade(400, 2);
    let diamonds = Stack {
        count: 4,
        ..Stack::one(264)
    };
    let (mut l, mut w, mut a) = open(Block::Anvil, &[sword, diamonds]);
    let offer = a.workshop().unwrap();
    assert_eq!(offer.levels, 2);
    assert!(!offer.affordable);
    let take = offer.command(Target::Inventory);
    l.act(&mut w, &mut a, AIM, false, Some(take));
    assert_eq!(a.workshop(), Some(offer));
    a.gear.levels = 8;
    let paid = a.workshop().unwrap();
    assert!(paid.affordable);
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.bag.fill(Some(Stack::one(1)));
    let take = paid.command(Target::Inventory);
    l.act(&mut w, &mut a, AIM, false, Some(take));
    assert_eq!(a.workshop(), Some(paid));
    assert_eq!(a.gear.levels, 8);
    a.pack.items.bag[0] = None;
    let mut forged = paid;
    forged.levels = 0;
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(forged.command(Target::Inventory)),
    );
    assert_eq!(a.workshop(), Some(paid));
    for _ in 0..2 {
        l.act(&mut w, &mut a, AIM, false, Some(take));
    }
    assert_eq!(a.gear.levels, 6);
    let result = a.pack.items.bag[0].unwrap();
    assert_eq!(result.damage(), 0);
    assert_eq!(result.spells(), sword.spells());
    assert!(!ItemSet::Chest.allows(result));
    assert_eq!(
        serde_json::from_str::<Stack>(&serde_json::to_string(&result).unwrap()).unwrap(),
        result
    );
    assert_eq!(
        a.pack.grid.slots[1],
        Some(Stack {
            count: 2,
            ..diamonds
        })
    );
    let (_, _, a) = open(
        Block::ChippedAnvil,
        &[
            Stack {
                meta: result.meta | 20,
                ..result
            },
            diamonds,
        ],
    );
    assert_eq!(a.workshop().unwrap().levels, 2);
}

#[test]
fn anvil_merges_equal_levels_and_rejects_conflicts() {
    let a = blade(1500, 2);
    let b = blade(1500, 2);
    let (_, _, actor) = open(Block::DamagedAnvil, &[a, b]);
    let offer = actor.workshop().unwrap();
    let d = b.durability().unwrap();
    assert_eq!(
        offer.result.damage(),
        1500 - d.remaining - d.total * 12 / 100
    );
    assert_eq!(offer.result.spells().level(16), 3);
    assert_eq!(offer.levels, 5);
    let smite = Stack {
        meta: 1 << 37,
        ..Stack::one(276)
    };
    let (_, _, actor) = open(Block::Anvil, &[a, smite]);
    assert_eq!(actor.workshop(), None);
}

#[test]
fn grindstone_returns_power_once_and_repairs_pairs() {
    let a = blade(1500, 2);
    let b = blade(1500, 0);
    let (mut l, mut w, mut actor) = open(Block::Grindstone, &[a]);
    let single = actor.workshop().unwrap();
    assert_eq!(single.power, 12);
    assert_eq!(single.result, b);
    actor.pack.grid.slots[1] = Some(b);
    l.act(
        &mut w,
        &mut actor,
        AIM,
        false,
        Some(single.command(Target::Cursor)),
    );
    assert!(actor.pack.cursor.is_none());
    let pair = actor.workshop().unwrap();
    let d = b.durability().unwrap();
    assert_eq!(pair.result.damage(), 1500 - d.remaining - d.total / 20);
    for _ in 0..2 {
        l.act(
            &mut w,
            &mut actor,
            AIM,
            false,
            Some(pair.command(Target::Cursor)),
        );
    }
    assert_eq!(actor.pack.cursor, Some(pair.result));
    assert_eq!(l.encounter.view(AIM.feet).rewards.len(), 1);
    l.collect_experience(&mut actor, AIM.feet);
    assert!(actor.gear.levels > 0 || actor.gear.progress >= 6);
    let (_, _, actor) = open(Block::Grindstone, &[b]);
    assert!(actor.workshop().is_none());
}

#[test]
fn smithing_requires_a_template_and_retains_wear_and_spells() {
    for (id, result) in [
        (276, 663),
        (278, 664),
        (277, 665),
        (279, 666),
        (293, 667),
        (310, 668),
        (311, 669),
        (312, 670),
        (313, 671),
        (419, 514),
    ] {
        let gear = if id == 276 {
            blade(59, 2)
        } else {
            Stack::one(id)
        };
        let pair = [Stack::one(662), gear];
        let (mut l, mut w, mut a) = open(Block::SmithingTable, &pair);
        assert!(a.workshop().is_none());
        a.pack.cursor = Some(Stack::one(265));
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(Command::Click(Slot::Grid(2), false)),
        );
        assert!(a.pack.grid.slots[2].is_none());
        a.pack.cursor = Some(Stack::one(644));
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(Command::Click(Slot::Grid(2), false)),
        );
        let offer = a.workshop().unwrap();
        assert_eq!(offer.result, Stack { id: result, ..gear });
        assert_eq!(offer.levels, 0);
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(offer.command(Target::Slot(Slot::Bag(1)))),
        );
        assert_eq!(a.pack.items.bag[1], Some(offer.result));
        assert!(a.pack.grid.slots.iter().all(Option::is_none));
    }
}

#[test]
fn stale_window_cancels_and_returns_private_inputs() {
    for block in [
        Block::Anvil,
        Block::ChippedAnvil,
        Block::DamagedAnvil,
        Block::Grindstone,
        Block::SmithingTable,
    ] {
        let input = if block == Block::SmithingTable {
            Stack::one(662)
        } else {
            blade(40, 1)
        };
        let (mut l, mut w, mut a) = open(block, &[input]);
        let mut saved: Explorer =
            serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert!(!l.validate_station(&mut w, &mut saved, AIM.feet));
        assert!(l.change(&mut w, SITE, Block::Air));
        assert!(l.change(&mut w, SITE, block));
        assert!(!l.validate_station(&mut w, &mut a, AIM.feet));
        for a in [saved, a] {
            assert!(matches!(a.station, Station::Closed));
            assert!(a.pack.grid.slots.iter().all(Option::is_none));
            assert_eq!(
                a.pack
                    .items
                    .belt
                    .iter()
                    .filter(|&&s| s == Some(input))
                    .count(),
                1
            );
        }
    }
}

#[test]
fn workshop_mounts_preserve_the_selected_face() {
    let mut w = World::new(7);
    let look = [0., 0., -1.];
    for (face, mount, turn) in [
        ([0, -1, 0], 0, 2),
        ([0, 1, 0], 2, 2),
        ([0, 0, -1], 1, 2),
        ([1, 0, 0], 1, 3),
        ([0, 0, 1], 1, 0),
        ([-1, 0, 0], 1, 1),
    ] {
        let hit = std::array::from_fn(|i| SITE[i] + face[i]);
        w.set(hit[0], hit[1], hit[2], Block::Stone);
        let (b, _) =
            crate::placement::prepare(&mut w, Block::Grindstone, (hit, SITE), look, [0.5; 3])
                .unwrap();
        assert_eq!(b.workshop_pose(), Some((mount, turn)));
    }
    assert_eq!(Block::Anvil.facing(look).workshop_pose(), Some((0, 1)));
}

#[test]
fn anvil_use_advances_one_stage_and_closes_on_break() {
    for base in [Block::Anvil, Block::ChippedAnvil, Block::DamagedAnvil] {
        let block = base.with_workshop_pose(0, 1);
        let (mut l, mut w, mut a) = open(block, &[blade(50, 1), Stack::one(264)]);
        a.gear.levels = 40;
        l.time = (0..1000u64)
            .find(|t| crate::environment::mix(w.seed() ^ t.rotate_left(13) ^ a.owner) % 100 < 12)
            .unwrap();
        let offer = a.workshop().unwrap();
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(offer.command(Target::Inventory)),
        );
        assert_eq!(a.gear.levels, 39);
        assert_eq!(at(&mut w, SITE), block.worn_anvil());
        assert_eq!(
            matches!(a.station, Station::Closed),
            base == Block::DamagedAnvil
        );
        assert_eq!(a.pack.items.belt[0], Some(offer.result));
    }
}

#[test]
fn anvil_prior_work_cap_does_not_charge_creative() {
    let mut sword = blade(1, 1);
    for work in 0..=6 {
        let (mut l, mut w, mut a) = open(Block::Anvil, &[sword, Stack::one(264)]);
        a.gear.levels = 99;
        let offer = a.workshop().unwrap();
        assert_eq!(offer.levels, 1 << work);
        assert_eq!(offer.affordable, work < 6);
        if work == 6 {
            l.act(
                &mut w,
                &mut a,
                AIM,
                false,
                Some(offer.command(Target::Cursor)),
            );
            assert_eq!(a.workshop(), Some(offer));
            a.mode = Mode::Creative;
            let creative = a.workshop().unwrap();
            assert!(creative.affordable);
            l.act(
                &mut w,
                &mut a,
                AIM,
                false,
                Some(creative.command(Target::Cursor)),
            );
            assert_eq!(a.pack.cursor, Some(creative.result));
            assert_eq!(a.gear.levels, 99);
            assert_eq!(at(&mut w, SITE), Block::Anvil);
        }
        sword = Stack {
            meta: offer.result.meta | 1,
            ..offer.result
        };
    }
}
