use super::*;
use crate::{CraftGrid, travel::Dimension};
use rustcraft_voxel::player::Player;

fn custody(l: &Life, a: &Explorer) -> bool {
    Life::check_custody([(Dimension::Overworld, l)].into_iter(), [a].into_iter()).is_ok()
}

fn tag(l: &mut Life, w: &World, text: &str) -> Stack {
    l.library
        .engrave(w, Stack::one(421), TagName::new(text).unwrap())
        .unwrap()
}

#[test]
fn paper_and_a_metal_nugget_make_a_blank_tag_on_either_diagonal() {
    for nugget in [371, 452, 606] {
        for (top, bottom) in [(0, 4), (1, 3)] {
            let mut g = CraftGrid::default();
            g.slots[top] = Some(Stack::one(nugget));
            g.slots[bottom] = Some(Stack::one(339));
            assert_eq!(g.result(false), Some(Stack::one(421)));
            g.slots.swap(top, bottom);
            assert_ne!(g.result(true), Some(Stack::one(421)));
        }
    }
    assert!(
        Stack {
            count: 64,
            ..Stack::one(421)
        }
        .valid()
    );
    for meta in [1, 2, 3, 7, 1 << 53, u64::MAX] {
        assert!(
            !Stack {
                meta,
                ..Stack::one(421)
            }
            .valid_for_transfer()
        );
    }
    assert!(
        !Stack {
            meta: 4,
            count: 2,
            id: 421
        }
        .valid()
    );
}

#[test]
fn bounded_unicode_command_and_wire_names() {
    for s in [
        "",
        "  ",
        "\t",
        "a\nb",
        "\0",
        "oops§b",
        "a\u{202e}b",
        &"a".repeat(51),
        &"🦀".repeat(26),
    ] {
        assert_eq!(TagName::new(s), None);
        assert!(serde_json::from_str::<TagName>(&serde_json::to_string(s).unwrap()).is_err());
    }
    for s in ["  Lila  ", "雨の日", &"🦀".repeat(25), &"花".repeat(50)] {
        let name = TagName::new(s).unwrap();
        assert_eq!(name.to_string(), s);
        let json = serde_json::to_string(&name).unwrap();
        assert_eq!(json, serde_json::to_string(s).unwrap());
        assert_eq!(serde_json::from_str::<TagName>(&json).unwrap(), name);
    }
    let old: BookView = serde_json::from_str(r#"{"held":null,"visible":[]}"#).unwrap();
    assert!(old.valid() && old.tags.is_empty());
    let mut v = BookView::default();
    for i in 1..=39 {
        v.tags.push((i * 4, "A".to_owned()));
    }
    assert!(v.valid());
    v.tags.push((40 * 4, "A".to_owned()));
    assert!(!v.valid());
    v.tags.remove(0);
    v.tags.swap(1, 2);
    assert!(!v.valid());
    assert!(
        serde_json::to_value(Life::default())
            .unwrap()
            .get("names")
            .is_none()
    );
}

#[test]
fn tag_quote_checks_authority_before_spending_or_wearing() {
    let blank = Stack {
        count: 2,
        ..Stack::one(421)
    };
    let (mut l, mut w, mut a) = open(Block::Anvil, &[blank]);
    assert!(a.workshop().is_none());
    assert_eq!(a.tag_input(), Some(blank));
    assert!(a.tag_offer("Name Tag").is_none());
    assert!(!a.tag_offer("Otto").unwrap().affordable);
    a.gear.levels = 2;
    let offer = a.tag_offer("Otto").unwrap();
    let command = offer.command(Target::Cursor);
    let mut other = a.clone();
    other.owner = a.owner.wrapping_add(1);
    l.act(&mut w, &mut other, AIM, false, Some(command));
    assert_eq!(other.tag_input(), Some(blank));
    assert!(other.pack.cursor.is_none());
    {
        let mut bad = offer;
        bad.levels = 0;
        l.act(
            &mut w,
            &mut a,
            AIM,
            false,
            Some(bad.command(Target::Cursor)),
        );
    }
    a.pack.cursor = Some(Stack::one(1));
    l.act(&mut w, &mut a, AIM, false, Some(command));
    assert_eq!(a.pack.cursor.take(), Some(Stack::one(1)));
    a.pack.grid.slots[1] = Some(Stack::one(421));
    assert!(a.tag_input().is_none() && a.workshop().is_none());
    l.act(&mut w, &mut a, AIM, false, Some(command));
    a.pack.grid.slots[1] = None;
    assert_eq!(a.tag_input(), Some(blank));
    assert_eq!(a.gear.levels, 2);
    assert!(l.library.is_empty());
    let json = serde_json::to_string(&command).unwrap();
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(serde_json::from_str(&json).unwrap()),
    );
    let named = a.pack.cursor.take().unwrap();
    assert!(named.has_payload() && !named.creative_copyable());
    assert!(!blank.has_payload() && blank.creative_copyable());
    assert_eq!(a.gear.levels, 1);
    assert_eq!(a.tag_input(), Some(Stack::one(421)));
    a.pack.items.bag[26] = Some(named);
    l.act(&mut w, &mut a, AIM, false, Some(command));
    assert!(a.pack.cursor.is_none());
    assert!(custody(&l, &a));
    a.pack.items.belt[0] = a.pack.grid.slots[0].take();
    a.pack.grid.slots[0] = a.pack.items.bag[26].take();
    a.books = l.book_view(&a, &Player::new(5));
    assert_eq!(a.books.tags, l.tag_view(&a));
    assert_eq!(a.books.tag_name(named), Some("Otto"));
    assert!(a.tag_offer("Otto").is_none());
    let take = a
        .tag_offer("Name Tag")
        .unwrap()
        .command(Target::Slot(Slot::Bag(7)));
    l.act(&mut w, &mut a, AIM, false, Some(take));
    let second = a.pack.items.bag[7].unwrap();
    assert_ne!(named.meta, second.meta);
    assert!(l.library.tag_name(named).is_none());
    assert_eq!(l.library.tag_name(second), Some("Name Tag"));
    assert_eq!(a.gear.levels, 0);
    assert!(custody(&l, &a));
}

#[test]
fn tag_custody_follows_the_item_across_dimensions_and_rejects_impostors() {
    let mut l = Life::default();
    let w = World::new(10);
    let mut a = Explorer::default();
    let named = tag(&mut l, &w, "海");
    a.pack.items.belt[0] = Some(named);
    assert!(custody(&l, &a));
    a.pack.cursor = Some(named);
    assert!(!custody(&l, &a));
    a.pack.cursor = None;
    a.pack.items.belt[0] = Some(Stack { id: 386, ..named });
    assert!(!custody(&l, &a));
    a.pack.items.belt[0] = Some(named);
    let mut nether = Life::default();
    nether.bring_homes(l.take_homes(&a));
    a.journey.dimension = Dimension::Nether;
    assert_eq!(nether.library.tag_name(named), Some("海"));
    assert_eq!(l.library.tag_name(named), None);
    assert!(
        Life::check_custody(
            [(Dimension::Overworld, &l), (Dimension::Nether, &nether)].into_iter(),
            [&a].into_iter()
        )
        .is_ok()
    );
    l.bring_homes(nether.take_homes(&a));
    a.journey.dimension = Dimension::Overworld;
    assert!(custody(&l, &a));
    a.pack.items.belt[0] = None;
    assert!(!custody(&l, &a));
    l.drop_stack([2.5, 116., 4.5], named);
    assert!(custody(&l, &a));
}

#[test]
fn use_reaches_only_live_creatures_on_the_near_side_of_a_wall_and_names_survive_reload() {
    let mut l = Life::default();
    let mut a = Explorer::default();
    let mut w = World::new(10);
    let aim = Aim {
        feet: [0.5, 116., 3.5],
        direction: [0., 0., -1.],
        hit: None,
        ..AIM
    };
    let origin = [0.5, 116., 0.5];
    l.spawn_creature(origin, Creature::Zombie);
    let id = l.entities[0].id;
    l.wild_since.insert(id, 0);
    a.pack.items.belt[0] = Some(Stack::one(421));
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(l.names.is_empty());
    let named = tag(&mut l, &w, "Aki");
    a.pack.items.belt[0] = Some(named);
    w.set(0, 117, 2, Block::Stone);
    let wall = Aim {
        hit: Some(([0, 117, 2], [0, 117, 3])),
        ..aim
    };
    l.act(&mut w, &mut a, wall, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(named));
    w.set(0, 117, 2, Block::Air);
    l.act(&mut w, &mut a, aim, false, Some(Command::RepeatUse));
    assert!(l.names.is_empty());
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    assert!(custody(&l, &a));
    assert!(!l.wild_since.contains_key(&id));
    let mut loaded: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let mut view = loaded.village_view(origin, 1, &loaded.visible(origin));
    assert_eq!(view.name_for(id), Some("Aki"));
    assert!(loaded.has_names());
    assert_eq!(loaded.name_for(id), view.name_for(id));
    assert!(view.valid());
    assert!(loaded.village_view(origin, 1, &[]).names.is_empty());
    view.names.push((id, "x".to_owned()));
    assert!(!view.valid());
    let other = tag(&mut loaded, &w, "Zed");
    a.pack.items.belt[0] = Some(other);
    a.mode = Mode::Creative;
    loaded.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(other));
    assert_eq!(loaded.names[&id], "Zed");
    loaded.entities[0].health = 0;
    assert!(!loaded.use_tag(&mut a, 0, 0));
    loaded.prune_names();
    assert!(loaded.names.is_empty());
}

#[test]
fn creative_keeps_levels_and_anvil_and_views_only_their_own_tag_inventory() {
    let (mut l, mut w, mut a) = open(Block::DamagedAnvil, &[Stack::one(421)]);
    a.mode = Mode::Creative;
    let command = a.tag_offer("Hana").unwrap().command(Target::Cursor);
    l.act(&mut w, &mut a, AIM, false, Some(command));
    assert_eq!(a.gear.levels, 0);
    assert_eq!(at(&mut w, SITE), Block::DamagedAnvil);
    let result = a.pack.cursor.unwrap();
    let restored: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let restored_a: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    let player = Player::new(5);
    assert_eq!(
        restored.book_view(&restored_a, &player).tag_name(result),
        Some("Hana")
    );
    assert_eq!(
        restored
            .book_view(&Explorer::default(), &player)
            .tag_name(result),
        None
    );
    assert!(custody(&restored, &restored_a));
}

#[test]
fn named_cube_children_inherit_their_label_but_the_dead_parent_does_not_resurface() {
    for k in [Creature::SulfurCube, Creature::Slime, Creature::MagmaCube] {
        let mut l = Life::default();
        let mut w = World::new(9);
        let mut a = Explorer::default();
        l.entity([0.5, 165., 0.5], Body::Creature(k), 8);
        a.pack.items.belt[0] = Some(tag(&mut l, &w, "Pearl"));
        assert!(l.use_tag(&mut a, 0, 0));
        let parent = l.entities.pop().unwrap();
        let id = parent.id;
        l.finish_creature(&mut w, parent, 0);
        assert!(!l.names.contains_key(&id));
        let young = l
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(_) | Body::Creature(_)))
            .collect::<Vec<_>>();
        assert!(young.len() >= 2, "{k:?}");
        assert!(young.iter().all(|e| l.names[&e.id] == "Pearl"));
    }
}

#[test]
fn offhand_name_tags_are_visible_only_to_the_carrier_at_full_capacity() {
    let mut life = Life::default();
    let world = World::new(17);
    let mut actor = Explorer::default();
    for (i, dest) in actor
        .pack
        .items
        .belt
        .iter_mut()
        .chain(&mut actor.pack.items.bag)
        .chain([
            &mut actor.pack.cursor,
            &mut actor.pack.grid.slots[0],
            &mut actor.gear.offhand,
        ])
        .enumerate()
    {
        *dest = Some(tag(&mut life, &world, &format!("Label {i}")));
    }
    let offhand = actor.gear.offhand.unwrap();
    assert_eq!(actor.offhand_view().unwrap().stack, Stack::one(421));
    let visible = life.book_view(&actor, &Player::new(17));
    assert!(visible.valid());
    assert_eq!(visible.tags.len(), 39);
    assert_eq!(visible.tag_name(offhand), Some("Label 38"));
    assert!(life.tag_view(&Explorer::default()).is_empty());
    assert!(custody(&life, &actor));
}
