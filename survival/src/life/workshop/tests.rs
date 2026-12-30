use super::*;
mod books;
mod tags;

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
fn each_anvil_repairs_maces_with_only_the_needed_breeze_rods() {
    let rod = Stack::one(crate::alchemy::BREEZE_ROD);
    let mace = Stack {
        meta: 126,
        ..Stack::one(678)
    };
    let (_, _, a) = open(Block::Anvil, &[mace, Stack::one(280)]);
    assert!(a.workshop().is_none());
    let (_, _, a) = open(Block::Anvil, &[mace, rod]);
    let partial = a.workshop().unwrap();
    assert_eq!((partial.levels, partial.result.damage()), (1, 1));
    let rods = Stack { count: 3, ..rod };
    let (mut life, mut world, mut actor) = open(Block::Anvil, &[mace, rods]);
    actor.gear.levels = 1;
    let denied = actor.workshop().unwrap();
    assert!(!denied.affordable);
    life.act(
        &mut world,
        &mut actor,
        AIM,
        false,
        Some(denied.command(Target::Cursor)),
    );
    assert!(actor.pack.cursor.is_none());
    assert_eq!(actor.workshop(), Some(denied));
    actor.gear.levels = 2;
    let take = actor.workshop().unwrap().command(Target::Cursor);
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Close));
    life.act(&mut world, &mut actor, AIM, false, Some(take));
    assert_eq!(actor.gear.levels, 2);
    assert!(actor.pack.cursor.is_none());
    assert_eq!(&actor.pack.items.belt[..2], &[Some(mace), Some(rods)]);
    for block in [Block::Anvil, Block::ChippedAnvil, Block::DamagedAnvil] {
        let (mut life, mut world, mut actor) = open(block, &[mace, rods]);
        actor.gear.levels = 2;
        let offer = actor.workshop().unwrap();
        assert_eq!((offer.levels, offer.result.damage()), (2, 0));
        let take = offer.command(Target::Cursor);
        for _ in 0..2 {
            life.act(&mut world, &mut actor, AIM, false, Some(take));
        }
        assert_eq!(actor.gear.levels, 0);
        assert_eq!(actor.pack.cursor, Some(offer.result));
        assert_eq!(&actor.pack.grid.slots[..2], &[None, Some(rod)]);
    }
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
fn repairing_a_pick_checks_the_destination_without_awarding_a_recipe() {
    use crate::progress::Goal;
    for (id, goal) in [(274, Goal::BetterPick), (270, Goal::Pick)] {
        let pick = Stack {
            meta: 38,
            ..Stack::one(id)
        };
        let (mut l, mut w, mut a) = open(Block::Grindstone, &[pick, pick]);
        assert!(!a.journal.has(goal));
        let pair = a.workshop().unwrap();
        let take = pair.command(Target::Cursor);
        l.act(&mut w, &mut a, AIM, false, Some(take));
        assert_eq!(a.pack.cursor, Some(pair.result));
        assert_eq!(a.journal.made[&id], 1);
        assert!(!a.journal.has(goal), "{goal:?} still on cursor");
        let stow = Command::Click(Slot::Belt(1), false);
        l.act(&mut w, &mut a, AIM, false, Some(stow));
        assert_eq!(a.pack.items.belt[1], Some(pair.result));
        assert_eq!(a.journal.has(goal), goal == Goal::BetterPick);
    }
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
        (529, 530),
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

#[test]
fn frost_walker_books_apply_only_to_boots_and_keep_real_wear() {
    use crate::enchant::FROST_WALKER;
    let book = Stack::one(403);
    assert_eq!(
        crate::labels::name(Some(book)),
        "Enchanted Book · Frost Walker I"
    );
    assert_eq!(
        book.spells().names().collect::<Vec<_>>(),
        [("Frost Walker", 1)]
    );
    assert!(!Stack { count: 2, ..book }.valid());
    assert!(!Stack { meta: 2, ..book }.valid());
    let (_, _, pair) = open(Block::Anvil, &[book, book]);
    let combined = pair.workshop().unwrap();
    assert_eq!(combined.levels, 4);
    let second = combined.result;
    assert_eq!(second.spells().level(FROST_WALKER), 2);
    let (_, _, grind) = open(Block::Grindstone, &[second]);
    assert_eq!(grind.workshop().unwrap().result, Stack::one(340));
    assert_eq!(grind.workshop().unwrap().power, 20);
    for id in [310, 311, 312, 276, 346] {
        let (_, _, actor) = open(Block::Anvil, &[Stack::one(id), book]);
        assert!(actor.workshop().is_none());
    }
    for id in [301, 305, 309, 313, 317, 671] {
        let boots = Stack {
            meta: 20 | (2 << 13),
            ..Stack::one(id)
        };
        let (mut life, mut w, mut actor) = open(Block::Anvil, &[boots, book]);
        actor.gear.levels = 3;
        let quote = actor.workshop().unwrap();
        assert_eq!(quote.levels, 2);
        life.act(
            &mut w,
            &mut actor,
            AIM,
            false,
            Some(quote.command(Target::Cursor)),
        );
        assert_eq!(actor.gear.levels, 1);
        assert_eq!(actor.pack.cursor, Some(quote.result));
        let first = quote.result;
        assert_eq!(first.damage(), 20);
        assert_eq!(
            first.spells().names().collect::<Vec<_>>(),
            [("Protection", 2), ("Frost Walker", 1)]
        );
        assert_eq!(first.durability(), boots.durability());
        let (_, _, pair) = open(Block::Anvil, &[first, first]);
        let next = pair.workshop().unwrap().result;
        assert_eq!(next.spells().level(FROST_WALKER), 2);
        assert_eq!(next.spells().level(0), 3);
        let (_, _, grind) = open(Block::Grindstone, &[first]);
        assert_eq!(
            grind.workshop().unwrap().result,
            Stack {
                meta: 20,
                ..Stack::one(id)
            }
        );
        let broken = Stack {
            meta: first.meta + u64::from(first.durability().unwrap().remaining),
            ..first
        };
        assert!(!broken.valid());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(broken).unwrap()).is_err());
        let mut grid = crate::CraftGrid::default();
        grid.slots[..2].fill(Some(first));
        assert_eq!(grid.result(false), Some(Stack::one(id)));
        let mut slot = Some(first);
        crate::wear_tool(&mut slot, first.durability().unwrap().remaining - 1);
        assert_eq!(slot.unwrap().spells(), first.spells());
        crate::wear_tool(&mut slot, 1);
        assert_eq!(slot, None);
        for stack in [book, second, first, next] {
            let saved = serde_json::to_value(stack).unwrap();
            assert_eq!(saved["meta"]["material"], stack.meta);
            assert_eq!(serde_json::from_value::<Stack>(saved).unwrap(), stack);
        }
        if id == 313 {
            let (_, _, smith) = open(
                Block::SmithingTable,
                &[Stack::one(662), first, Stack::one(644)],
            );
            assert_eq!(smith.workshop().unwrap().result, Stack { id: 671, ..first });
            let (_, _, repair) = open(Block::Anvil, &[first, Stack::one(264)]);
            let repaired = repair.workshop().unwrap().result;
            assert_eq!(repaired.damage(), 0);
            assert_eq!(repaired.spells(), first.spells());
        }
    }
}

#[test]
fn frost_walker_step_tracks_equipping_landing_movement_and_other_players() {
    let book = Stack {
        meta: 1,
        ..Stack::one(403)
    };
    let (mut life, mut w, mut a) = open(Block::Anvil, &[Stack::one(301), book]);
    a.gear.levels = 4;
    let quote = a.workshop().unwrap();
    life.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(quote.command(Target::Inventory)),
    );
    life.act(&mut w, &mut a, AIM, false, Some(Command::Close));
    let mut p = Player::new(77);
    p.relocate([15.5, 111., -15.5]);
    for x in 15..=20 {
        for y in 111..=113 {
            w.set(x, y, -16, Block::Air);
        }
        w.set(
            x,
            110,
            -16,
            if x == 15 { Block::Stone } else { Block::Water },
        );
    }
    w.set(19, 110, -17, Block::Water);
    w.set(19, 111, -17, Block::Air);
    p.step(&mut w, Default::default(), false, 1. / 60.);
    assert!(p.grounded());
    life.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(w.get(16, 110, -16), Block::Water);
    a.station = Station::Pack;
    life.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::QuickMove(Slot::Belt(0))),
    );
    assert_eq!(a.gear.armor[3], Some(quote.result));
    let other = Explorer::default();
    let mut swimmer = Player::new(77);
    swimmer.relocate([17.5, 110., -15.5]);
    life.tick_players(&mut w, [(&a, &p), (&other, &swimmer)]);
    life.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(w.get(16, 110, -16), Block::FrostedIce);
    assert_eq!(w.get(17, 110, -16), Block::Water);
    assert_eq!(w.get(19, 110, -16), Block::FrostedIce);
    assert_eq!(w.get(19, 110, -17), Block::Water);
    assert_eq!(w.get(20, 110, -16), Block::Water);
    w.set(16, 110, -16, Block::Water);
    life.tick_avatar(&mut w, &mut a, &mut p, true);
    assert_eq!(w.get(16, 110, -16), Block::Water);
    let mut a: Explorer = serde_json::from_value(serde_json::to_value(a).unwrap()).unwrap();
    life.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(w.get(16, 110, -16), Block::FrostedIce);
    life.tick_actor(&mut w, &mut a, [16.5, 111.5, -15.5], true);
    assert_eq!(w.get(20, 110, -16), Block::Water);
    life.tick_actor(&mut w, &mut a, [16.5, 111., -15.5], false);
    assert_eq!(w.get(20, 110, -16), Block::FrostedIce);
    assert_eq!(a.gear.armor[3], Some(quote.result));
}

#[test]
fn frost_walker_spares_boots_on_contact_but_does_not_protect_from_lava() {
    let (_, _, actor) = open(Block::Anvil, &[Stack::one(301), Stack::one(403)]);
    let boots = actor.workshop().unwrap().result;
    for (block, y) in [
        (Block::MagmaBlock, 111.),
        (Block::Campfire, 110.4375),
        (Block::SoulCampfire, 110.4375),
        (Block::Lava, 110.),
    ] {
        let mut w = World::new(77);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.gear.armor[3] = Some(boots);
        w.set(15, 110, -16, block);
        life.tick_actor(&mut w, &mut actor, [15.5, y, -15.5], false);
        assert_eq!(actor.vitals.health < 20, block == Block::Lava, "{block:?}");
        if block != Block::Lava {
            assert_eq!(actor.gear.armor[3], Some(boots));
        }
    }
}

#[test]
fn frost_walker_uses_the_ground_plane_and_stops_while_riding_or_flying() {
    let (mut life, mut w, mut actor) = open(Block::Anvil, &[Stack::one(309), Stack::one(403)]);
    actor.gear.armor[3] = Some(actor.workshop().unwrap().result);
    let feet = [8.5, 116.5, 8.5];
    w.set(8, 116, 8, Block::Slab);
    for x in 10..=12 {
        w.set(x, 115, 8, Block::Water);
        w.set(x, 116, 8, if x == 10 { Block::Stone } else { Block::Air });
    }
    w.set(9, 116, 8, Block::Water);
    w.set(9, 117, 8, Block::Air);
    actor.mount = Some(Ride::Craft(77));
    life.frost_walk(&mut w, &mut actor, feet, None);
    assert_eq!(w.get(11, 115, 8), Block::Water);
    actor.mount = None;
    actor.flying = true;
    life.frost_walk(&mut w, &mut actor, feet, None);
    assert_eq!(w.get(11, 115, 8), Block::Water);
    actor.flying = false;
    life.tick_actor(&mut w, &mut actor, feet, false);
    assert_eq!(w.get(11, 115, 8), Block::FrostedIce);
    assert_eq!(w.get(12, 115, 8), Block::Water);
    assert_eq!(w.get(10, 115, 8), Block::Water);
    assert_eq!(w.get(9, 116, 8), Block::Water);
}

#[test]
fn copper_hoe_crafting_repair_and_recycling_keep_wear_and_material_separate() {
    use crate::{CraftGrid, Furnace, creative};
    let mut grid = CraftGrid::default();
    let mut hoe = Stack::one(722);
    assert_eq!(
        creative::search("copper_hoe")
            .map(|(_, s, _)| s)
            .collect::<Vec<_>>(),
        [hoe]
    );
    assert_eq!(crate::item(722).unwrap().wear, 190);
    for stick in [0, 1] {
        grid.slots = [None; 9];
        for index in [0, 1] {
            grid.slots[index] = Some(Stack::one(605));
        }
        for index in [3, 6] {
            grid.slots[index + stick] = Some(Stack::one(280));
        }
        assert_eq!(grid.result(false), None);
        assert_eq!(grid.result(true), Some(hoe));
        grid.slots[0] = Some(Stack::one(606));
        assert_eq!(grid.result(true), None);
    }

    hoe.meta = 189;
    assert!(hoe.valid());
    assert!(!Stack { meta: 190, ..hoe }.valid());
    let spells = (0..100)
        .find_map(|seed| crate::enchant::roll(722, 20, seed))
        .unwrap();
    hoe.enchant(spells);
    let saved: Stack = serde_json::from_str(&serde_json::to_string(&hoe).unwrap()).unwrap();
    assert_eq!(saved.damage(), 189);
    assert_eq!(saved.spells(), spells);
    let (_, _, actor) = open(Block::Anvil, &[saved, Stack::one(605)]);
    let repaired = actor.workshop().unwrap().result;
    assert_eq!(repaired.damage(), 142);
    assert_eq!(repaired.spells(), spells);
    let (_, _, actor) = open(Block::Anvil, &[saved, Stack::one(606)]);
    assert!(actor.workshop().is_none());
    for station in [Block::Furnace, Block::BlastFurnace] {
        assert_eq!(Furnace::result_at(station, saved), Some(Stack::one(606)));
        assert_eq!(
            Furnace::result_at(station, Stack { meta: 190, ..hoe }),
            None
        );
    }
    assert_eq!(Furnace::result_at(Block::Smoker, saved), None);
}

#[test]
fn spent_copper_hoes_cannot_be_transferred_or_restored_as_legacy_gear() {
    for (meta, count) in [(190, 1), (0, 2), (0, 0)] {
        let s = Stack {
            id: 722,
            meta,
            count,
        };
        let json = serde_json::json!({"id":722,"meta":meta,"count":count});
        assert!(!s.valid_for_transfer());
        assert!(serde_json::from_value::<Stack>(json).is_err());
    }
    let stack = Stack {
        meta: 189,
        ..Stack::one(722)
    };
    let saved = serde_json::to_value(stack).unwrap();
    assert_eq!(saved["meta"]["material"], 189);
    assert_eq!(serde_json::from_value::<Stack>(saved).unwrap(), stack);
}

#[test]
fn smithing_rechecks_the_pattern_and_charges_once_for_a_replacement() {
    use crate::trim::{BOLT, WILD};
    let gold = Stack::one(266);
    let armor = Stack::one(311).with_trim(BOLT, gold).unwrap();
    let (mut life, mut world, mut actor) =
        open(Block::SmithingTable, &[Stack::one(WILD), armor, gold]);
    let offer = actor.workshop().unwrap();
    let collect = offer.command(Target::Cursor);
    assert_eq!(offer.result.trim().unwrap().template(), WILD);
    actor.pack.grid.slots[0] = Some(Stack::one(BOLT));
    assert!(actor.workshop().is_none());
    life.act(&mut world, &mut actor, AIM, false, Some(collect));
    assert_eq!(
        &actor.pack.grid.slots[..3],
        &[Some(Stack::one(BOLT)), Some(armor), Some(gold)]
    );
    assert!(actor.pack.cursor.is_none());
    actor.pack.grid.slots[0] = Some(Stack::one(WILD));
    for _ in 0..2 {
        life.act(&mut world, &mut actor, AIM, false, Some(collect));
    }
    assert_eq!(actor.pack.cursor, Some(offer.result));
    assert!(actor.pack.grid.slots.iter().all(Option::is_none));
}

#[test]
fn copper_tools_are_forged_repaired_and_recycled_with_their_own_metal() {
    use crate::{CraftGrid, Furnace, Inventory, creative};
    for (id, key, shape) in [
        (761, "copper_sword", b"C..C..S.."),
        (762, "copper_pickaxe", b"CCC.S..S."),
        (763, "copper_shovel", b"C..S..S.."),
        (764, "copper_axe", b"CC.CS..S."),
    ] {
        let tool = Stack::one(id);
        assert!(creative::search(key).any(|(_, s, _)| s == tool));
        let mut grid = CraftGrid::default();
        for mirrored in [false, true] {
            grid.slots = std::array::from_fn(|i| {
                let cell = if mirrored { i / 3 * 3 + 2 - i % 3 } else { i };
                match shape[cell] {
                    b'C' => Some(Stack::one(605)),
                    b'S' => Some(Stack::one(280)),
                    _ => None,
                }
            });
            assert_eq!(grid.result(false), None);
            let first = if mirrored { 2 } else { 0 };
            grid.slots[first] = Some(Stack::one(606));
            assert_eq!(grid.result(true), None);
            grid.slots[first] = Some(Stack::one(605));
            assert_eq!(grid.collect(true, &mut Inventory::default()), Some(tool));
            assert_eq!(grid.slots, [None; 9]);
        }
        let mut worn = Stack { meta: 189, ..tool };
        assert!(worn.valid_for_transfer());
        let broken = Stack { meta: 190, ..tool };
        assert!(!broken.valid_for_transfer());
        let ranks = (0..100)
            .find_map(|seed| crate::enchant::roll(id, 20, seed))
            .unwrap();
        worn.enchant(ranks);
        let json = serde_json::to_value(worn).unwrap();
        let saved: Stack = serde_json::from_value(json).unwrap();
        assert_eq!(saved, worn);
        let (_, _, actor) = open(Block::Anvil, &[saved, Stack::one(605)]);
        let repaired = actor.workshop().unwrap().result;
        assert_eq!(
            (repaired.id, repaired.damage(), repaired.spells()),
            (id, 142, ranks)
        );
        let (_, _, actor) = open(Block::Anvil, &[saved, Stack::one(265)]);
        assert!(actor.workshop().is_none());
        for station in [Block::Furnace, Block::BlastFurnace] {
            assert_eq!(Furnace::result_at(station, saved), Some(Stack::one(606)));
            assert_eq!(Furnace::result_at(station, broken), None);
        }
        assert_eq!(Furnace::result_at(Block::Smoker, saved), None);
    }
}

#[test]
fn fresh_lapis_and_historical_dye_pay_for_the_same_inlay_without_reapplying_it() {
    let gear = Stack::one(310);
    let lapis = Stack::one(775);
    let dye = Stack::dye(4).unwrap();
    for template in crate::trim::TEMPLATES {
        let quote = |piece, gem| {
            let (_, _, actor) = open(Block::SmithingTable, &[Stack::one(template), piece, gem]);
            actor.workshop().map(|offer| offer.result)
        };
        let fresh = quote(gear, lapis).unwrap();
        assert_eq!(fresh.trim().unwrap().name(), "Lapis Lazuli");
        assert_eq!(quote(gear, dye), Some(fresh));
        assert_eq!(quote(fresh, lapis), None);
        assert_eq!(quote(fresh, dye), None);
    }
}
