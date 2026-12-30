use super::*;
use Creature::WanderingTrader;

fn aim(slot: usize) -> Aim {
    Aim {
        feet: [0.5, 181., 0.5],
        direction: [0., 0., -1.],
        slot,
        hit: None,
        can_place: false,
    }
}

fn stall(id: u64) -> Life {
    let mut l = Life::default();
    l.entity([0.5, 181., -1.5], Body::Creature(WanderingTrader), 20);
    l.entities[0].id = id;
    l.next_id = id;
    l
}

fn purchase(l: &mut Life, w: &mut World, a: &mut Explorer, slot: usize) {
    l.act(w, a, aim(slot), false, Some(Command::Use));
}

fn amounts(a: &Explorer, goods: Stack) -> usize {
    let pack = &a.pack.items;
    pack.belt
        .iter()
        .chain(&pack.bag)
        .flatten()
        .filter(|s| s.id == goods.id && s.meta == goods.meta)
        .map(|s| usize::from(s.count))
        .sum()
}

#[test]
fn all_shipments_are_distinct_and_stack_safe() {
    let mut w = World::new(7);
    let mut all = BTreeSet::new();
    let mut prices = BTreeSet::new();
    for id in 1..=1024 {
        let mut choices = BTreeSet::new();
        for slot in 0..9 {
            let o = offer(id, slot, 0).unwrap();
            assert!(o.cost.valid() && o.goods.valid(), "{o:?}");
            let advertised = if slot < 2 { o.cost } else { o.goods };
            let key = (
                slot < 2,
                advertised.id,
                if advertised.id == 257 {
                    0
                } else {
                    advertised.meta
                },
            );
            assert!(choices.insert(key));
            if advertised.id == 257 {
                assert!(advertised.spells().names().next().is_some());
                prices.insert(o.cost.count);
            }
            if !all.insert(key) {
                continue;
            }
            let mut l = stall(id);
            for turn in 0..=o.stock {
                let mut buyer = Explorer {
                    owner: 1 + u64::from(turn % 2),
                    ..Default::default()
                };
                buyer.pack.items.belt[slot] = Some(o.cost);
                let view = l.village_view(aim(slot).feet, buyer.owner, &l.resident_views());
                assert!(view.valid());
                assert_eq!(
                    view.trader_offer(&l.entities[0], slot),
                    Some(TraderOffer {
                        sold_out: turn == o.stock,
                        ..o
                    })
                );
                purchase(&mut l, &mut w, &mut buyer, slot);
                if turn < o.stock {
                    assert_eq!(
                        amounts(&buyer, o.goods),
                        usize::from(o.goods.count),
                        "{turn} {o:?}"
                    );
                    assert_eq!(amounts(&buyer, o.cost), 0);
                } else {
                    assert_eq!(amounts(&buyer, o.goods), 0);
                    assert_eq!(amounts(&buyer, o.cost), usize::from(o.cost.count));
                }
                if turn + 1 == o.stock {
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                }
            }
        }
    }
    assert_eq!(prices, (6..=20).collect());
    assert_eq!(all.len(), 102);
    assert!(all.contains(&(false, 721, 0)));
    assert!(!all.contains(&(false, 351, 15)));
}

#[test]
fn pay_and_receive_only_as_one_successful_visible_survival_action() {
    let mut w = World::new(7);
    let slot = 2;
    let (id, o) = (1..)
        .find_map(|id| {
            let o = offer(id, slot, 0)?;
            (o.cost.count >= 3).then_some((id, o))
        })
        .unwrap();
    let mut l = stall(id);
    let mut a = Explorer::default();
    let refused = |l: &mut Life, a: &mut Explorer, payment: Option<Stack>, w: &mut World| {
        a.pack.items.belt[slot] = payment;
        let before = a.pack.items.clone();
        purchase(l, w, a, slot);
        assert!(l.families.markets.is_empty());
        assert_eq!(a.pack.items, before);
    };
    refused(&mut l, &mut a, None, &mut w);
    for bad in [
        Stack::one(264),
        Stack {
            count: o.cost.count - 1,
            ..o.cost
        },
        Stack { meta: 1, ..o.cost },
        Stack {
            count: 65,
            ..o.cost
        },
    ] {
        refused(&mut l, &mut a, Some(bad), &mut w);
    }
    a.mode = Mode::Creative;
    refused(&mut l, &mut a, Some(o.cost), &mut w);
    a.mode = Mode::Survival;
    w.set(0, 182, -1, Block::Stone);
    refused(&mut l, &mut a, Some(o.cost), &mut w);
    w.set(0, 182, -1, Block::Air);
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.bag.fill(Some(Stack::one(1)));
    refused(
        &mut l,
        &mut a,
        Some(Stack {
            count: o.cost.count + 1,
            ..o.cost
        }),
        &mut w,
    );
    a.pack.items.belt[slot] = Some(o.cost);
    purchase(&mut l, &mut w, &mut a, slot);
    assert_eq!(a.pack.items.belt[slot], Some(o.goods));
    assert_eq!(l.families.markets[&id].used[slot], 1);
}

#[test]
fn views_show_only_visible_traders_and_nine_bits_of_shared_availability() {
    use recovery::{TraderStock, VillageView};
    let mut l = stall(2);
    l.entity([0., 181., -4.], Body::Creature(WanderingTrader), 20);
    l.entity([0., 181., -3.], Body::Creature(Creature::TraderLlama), 20);
    let mask = |id| TraderStock {
        id,
        sold_out: 0,
        browsing: None,
    };
    let feet = aim(0).feet;
    assert_eq!(
        l.village_view(feet, 1, &l.resident_views()[..1]).traders,
        vec![mask(2)]
    );
    l.entities.reverse();
    let mut view = l.village_view(feet, 1, &l.resident_views());
    assert_eq!(view.traders, vec![mask(2), mask(3)]);
    assert!(view.valid());
    let e = &l.entities[1];
    assert!(view.trader_offer(e, 8).is_some());
    assert!(view.trader_offer(e, 9).is_none());
    let mut fake = l.entities[0].clone();
    fake.id = e.id;
    assert!(view.trader_offer(&fake, 0).is_none());
    fake.body = e.body;
    fake.health = 0;
    assert!(view.trader_offer(&fake, 0).is_none());
    let mut saved = serde_json::to_value(&view).unwrap();
    saved["traders"][0]
        .as_object_mut()
        .unwrap()
        .remove("browsing");
    let free: VillageView = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(free.traders, view.traders);
    saved.as_object_mut().unwrap().remove("traders");
    let old: VillageView = serde_json::from_value(saved).unwrap();
    assert!(old.valid() && old.trader_offer(e, 0).is_none());
    for stock in &mut view.traders {
        stock.browsing = Some(true);
    }
    assert!(!view.valid());
    view.traders[1].browsing = Some(false);
    view.traders[0].sold_out = 511;
    assert!(
        view.valid()
            && (0..9).all(|slot| view.trader_offer(&l.entities[2], slot).unwrap().sold_out)
    );
    view.traders[0].sold_out = 512;
    assert!(!view.valid());
    for ids in [
        vec![0],
        vec![2, 2],
        vec![2, 1],
        (1..=Life::VIEW_LIMIT as u64 + 1).collect(),
    ] {
        view.traders = ids.into_iter().map(mask).collect();
        assert!(!view.valid());
    }
}

#[test]
fn old_saves_start_fresh_bad_counts_fail_and_no_market_survives_a_dead_actor() {
    let id = 7;
    let l = stall(id);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let mut w = World::new(7);
    let mut a = Explorer::default();
    let o = offer(id, 0, 0).unwrap();
    a.pack.items.belt[0] = Some(o.cost);
    purchase(&mut l, &mut w, &mut a, 0);
    let mut save = serde_json::to_value(&l).unwrap();
    assert_eq!(save["families"]["markets"]["7"]["used"][0], 1);
    for bad in [serde_json::json!(o.stock + 1), serde_json::json!(-1)] {
        save["families"]["markets"]["7"]["used"][0] = bad;
        assert!(serde_json::from_value::<Life>(save.clone()).is_err());
    }
    save["families"]["markets"]["7"]["used"] = serde_json::json!([1, 0, 0]);
    assert!(serde_json::from_value::<Life>(save).is_err());
    l.entities[0].health = 0;
    l.retire_visitors(&w, &[]);
    assert!(l.families.markets.is_empty());
}

fn last_ticks() -> (Life, World, Explorer, Player) {
    let mut l = stall(1);
    l.families.visitors.insert(1, 2);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut w = World::new(7);
    for z in -3..=3 {
        w.set(0, 180, z, Block::Stone);
    }
    let a = Explorer::default();
    let mut p = Player::new(7);
    p.feet = aim(0).feet;
    p.pitch = 0.;
    p.yaw = 0.;
    (l, w, a, p)
}

#[test]
fn an_open_offer_holds_the_last_two_ticks_without_a_purchase() {
    let (mut l, mut w, mut a, mut p) = last_ticks();
    purchase(&mut l, &mut w, &mut a, 0);
    let at = l.entities[0].at;
    for t in 0..1200 {
        p.sneaking = t > 15;
        p.slot = t % 9;
        if t == 40 {
            p.feet[2] = at[2] + 4.;
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.families.visitors.get(&1), Some(&2), "tick {t}");
        assert_eq!(l.entities[0].at, at);
        assert!(l.families.markets.is_empty());
    }
    p.feet[2] += 0.01;
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.families.visitors[&1], 1);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.entities.iter().all(|e| e.id != 1));
}

#[test]
fn the_counter_follows_the_customer_and_releases_on_interruption() {
    for cause in [
        "close",
        "toggle",
        "injury",
        "turn",
        "wall",
        "swim",
        "fall",
        "disconnect",
        "creative",
        "save",
    ] {
        let (mut l, mut w, mut a, mut p) = last_ticks();
        purchase(&mut l, &mut w, &mut a, 0);
        let mut rival = Explorer {
            owner: 2,
            ..Default::default()
        };
        let see = |l: &Life, buyer: &Explorer| {
            l.village_view(aim(0).feet, buyer.owner, &l.resident_views())
                .traders[0]
                .browsing
        };
        assert_eq!(see(&l, &a), Some(true));
        assert_eq!(see(&l, &rival), Some(false));
        purchase(&mut l, &mut w, &mut rival, 0);
        let o = offer(1, 4, 0).unwrap();
        rival.pack.items.belt[4] = Some(o.cost);
        purchase(&mut l, &mut w, &mut rival, 4);
        assert_eq!(rival.pack.items.belt[4], Some(o.cost));
        assert!(l.families.markets.is_empty());
        assert_eq!(see(&l, &a), Some(true));
        match cause {
            "close" => l.close(&mut a, p.feet),
            "toggle" => purchase(&mut l, &mut w, &mut a, 0),
            "injury" => l.entities[0].health -= 1,
            "turn" => p.yaw = std::f32::consts::PI,
            "wall" => {
                w.set(0, 182, -1, Block::Stone);
            }
            "swim" => {
                w.set(0, 181, -2, Block::Water);
            }
            "fall" => {
                w.set(0, 180, -2, Block::Air);
            }
            "creative" => a.mode = Mode::Creative,
            "save" => {
                let saved = serde_json::to_value(&l).unwrap();
                assert!(saved["families"].get("browsing").is_none());
                l = serde_json::from_value(saved).unwrap();
            }
            "disconnect" => (),
            _ => unreachable!(),
        }
        if cause == "disconnect" {
            l.tick_players(&mut w, [(&rival, &p)]);
        } else {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(see(&l, &rival), None, "{cause}");
        assert_eq!(l.families.visitors[&1], 1, "{cause}");
    }
}

#[test]
fn the_trader_can_finish_a_night_drink_while_the_customer_browses() {
    let (mut l, mut w, mut a, p) = last_ticks();
    l.set_world_time(15000);
    purchase(&mut l, &mut w, &mut a, 0);
    for _ in 0..40 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(l.families.visitors[&1], 2);
    assert!(
        l.elixir_view(p.feet, &l.visible(p.feet), &a, std::iter::empty())
            .creature(1)
            .invisible
    );
}

#[test]
fn every_offer_matches_its_pool_currency_quantity_and_limit() {
    // Key the expected merchandise by stable inventory names so a swapped
    // dye, sapling, potion or flower variant cannot hide behind its item ID.
    use crate::creative;
    let names: BTreeMap<_, _> = (0..creative::PALETTE.len())
        .filter_map(|i| Some((creative::key(i)?, creative::stack(i)?)))
        .collect();
    let mut expected = BTreeSet::new();
    // Board section, payment, goods, available transactions, merchandise.
    for (section, pay, take, stock, keys) in [
        (0, 1, 1, 2, "potion_water hay_block"),
        (0, 1, 2, 2, "water_bucket milk"),
        (0, 1, 3, 2, "fermented_spider_eye"),
        (0, 4, 1, 2, "baked_potato"),
        (1, 1, 1, 6, "packed_ice"),
        (1, 6, 1, 6, "blue_ice"),
        (1, 1, 4, 2, "gunpowder"),
        (1, 3, 3, 6, "podzol"),
        (
            1,
            1,
            8,
            4,
            "acacia_log birch_log dark_oak_log jungle_log oak_log spruce_log cherry_log mangrove_log pale_oak_log poplar_log",
        ),
        (1, 1, 1, 1, "iron_pickaxe"),
        (1, 5, 1, 1, "potion_long_invisibility"),
        (
            2,
            1,
            3,
            12,
            "white_dye orange_dye magenta_dye light_blue_dye yellow_dye lime_dye pink_dye gray_dye light_gray_dye cyan_dye purple_dye blue_dye brown_dye green_dye red_dye black_dye shelf_mushroom",
        ),
        (2, 3, 1, 4, "tropical_fish_bucket pufferfish_bucket"),
        (2, 2, 1, 5, "sea_pickle glowstone ice_crystal"),
        (2, 4, 1, 5, "slimeball"),
        (2, 5, 1, 5, "nautilus_shell"),
        (
            2,
            1,
            1,
            12,
            "fern yellow_flower poppy allium azure_bluet red_tulip orange_tulip white_tulip pink_tulip oxeye_daisy cornflower seeds beetroot_seeds pumpkin_seeds melon_seeds wildflowers tall_dry_grass",
        ),
        (2, 1, 1, 8, "sugar_canes blue_orchid"),
        (2, 1, 1, 4, "pumpkin"),
        (2, 3, 1, 12, "kelp firefly_bush"),
        (
            2,
            3,
            1,
            8,
            "cactus brain_coral_block bubble_coral_block fire_coral_block horn_coral_block tube_coral_block",
        ),
        (2, 1, 1, 7, "lily_of_the_valley open_eyeblossom"),
        (
            2,
            5,
            1,
            8,
            "acacia_sapling birch_sapling dark_oak_sapling jungle_sapling oak_sapling spruce_sapling cherry_sapling pale_oak_sapling mangrove_propagule poplar_sapling",
        ),
        (
            2,
            1,
            3,
            4,
            "vines pale_hanging_moss brown_mushroom red_mushroom",
        ),
        (2, 1, 5, 2, "lily_pad"),
        (
            2,
            1,
            2,
            5,
            "small_dripleaf pointed_dripstone sulfur_spike icicle rooted_dirt moss_block pale_moss_block",
        ),
        (2, 1, 8, 8, "sand"),
        (2, 1, 4, 6, "red_sand"),
        (2, 2, 1, 12, "golden_dandelion"),
        (2, 1, 1, 5, "name_tag"),
    ] {
        for key in keys.split_whitespace() {
            let s = names.get(key).unwrap_or_else(|| panic!("missing {key}"));
            assert!(expected.insert((section, s.id, s.meta, pay, take, stock)));
        }
    }
    let mut actual = BTreeSet::new();
    for id in 1..=1024 {
        for slot in 0..9 {
            let o = offer(id, slot, 0).unwrap();
            let (section, item, emeralds) = match slot {
                0..=1 => (0, o.cost, o.goods),
                2..=3 => (1, o.goods, o.cost),
                _ => (2, o.goods, o.cost),
            };
            assert_eq!((emeralds.id, emeralds.meta), (388, 0));
            let (meta, pay) = if item.id == 257 {
                assert!(item.spells().names().next().is_some());
                assert!((6..=20).contains(&o.cost.count));
                (0, 1)
            } else {
                (item.meta, o.cost.count)
            };
            actual.insert((section, item.id, meta, pay, o.goods.count, o.stock));
        }
    }
    assert_eq!(expected.len(), 102);
    assert_eq!(actual, expected);
}

#[test]
fn empty_selected_slot_browses_unless_the_other_hand_can_buy_that_row() {
    let (mut l, mut w, mut a, _) = last_ticks();
    let slot = 4;
    let q = offer(1, slot, 0).unwrap();
    a.gear.offhand = Some(Stack::one(264));
    purchase(&mut l, &mut w, &mut a, slot);
    assert!(l.families.browsing.contains_key(&1));
    assert_eq!(a.gear.offhand, Some(Stack::one(264)));
    let mut rival = Explorer {
        owner: 2,
        ..Default::default()
    };
    rival.gear.offhand = Some(q.cost);
    purchase(&mut l, &mut w, &mut rival, slot);
    assert!(l.families.markets.is_empty());
    assert_eq!(rival.gear.offhand, Some(q.cost));

    a.gear.offhand = Some(q.cost);
    w.set(0, 182, -1, Block::Stone);
    purchase(&mut l, &mut w, &mut a, slot);
    assert!(l.families.markets.is_empty());
    assert_eq!(a.gear.offhand, Some(q.cost));
    w.set(0, 182, -1, Block::Air);
    purchase(&mut l, &mut w, &mut a, slot);
    assert_eq!(a.interaction.hand, Hand::Off);
    assert!(a.gear.offhand.is_none());
    assert_eq!(amounts(&a, q.goods), usize::from(q.goods.count));
    assert_eq!(l.families.markets[&1].used[slot], 1);
    assert!(l.families.browsing.contains_key(&1));
}
