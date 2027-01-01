use super::*;
use crate::{life::Command, progress::Mode};
use rustcraft_voxel::{Generator, maps::WINDOW};

fn aim() -> Aim {
    Aim {
        feet: [0.5, 100., -0.25],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    }
}

#[test]
fn each_landmark_has_one_portable_and_round_trips_signed_coordinates() {
    let mut kinds = std::collections::BTreeSet::new();
    for id in 820..=835 {
        let blank = Stack::one(id);
        assert!(kinds.insert(blank.explorer_landmark().unwrap()));
        assert!(blank.valid() && blank.explorer_target().is_none());
        for pos in [[0, 0], [-1, 1], [15_999_999, -15_999_999]] {
            let marked = blank.mark_map(pos).unwrap();
            assert_eq!(marked.explorer_target(), Some(pos));
            assert!(marked.valid() && marked.mark_map([1, 1]).is_none());
            assert_eq!(
                serde_json::from_str::<Stack>(&serde_json::to_string(&marked).unwrap()).unwrap(),
                marked
            );
            assert!(Stack::checked(id, marked.meta, 64).is_some());
            assert!(Stack::checked(id, marked.meta, 65).is_none());
        }
        assert!(blank.mark_map([-16_000_000, 0]).is_none());
        for meta in [1, 1 << 25, (1 << 50) - 1, 1 << 50, u64::MAX] {
            assert!(Stack::checked(id, meta, 1).is_none());
        }
    }
}

#[test]
fn a_map_remains_bound_after_trading_and_travel_without_using_an_atlas_slot() {
    for mode in [Mode::Survival, Mode::Creative] {
        let mut world = World::with_generator(371, Generator::Fields);
        let mut life = Life::default();
        let mut actor = Explorer {
            mode,
            ..Default::default()
        };
        let blank = Stack::one(822);
        actor.pack.items.belt[0] = Some(blank);
        let use_it = |l: &mut Life, w: &mut World, a: &mut Explorer| {
            l.act(w, a, aim(), false, Some(Command::Use));
        };
        let mut wilderness = World::with_generator(371, Generator::FieldsWilderness);
        use_it(&mut life, &mut wilderness, &mut actor);
        assert_eq!(actor.pack.items.belt[0], Some(blank));
        assert_eq!(
            actor.interaction.message(life.time),
            Some(Feedback::NoLandmark)
        );
        assert!(!actor.journal.used.contains_key(&822));
        life.time += 20;
        use_it(&mut life, &mut world, &mut actor);
        let marked = actor.pack.items.belt[0].take().unwrap();
        let expected = explorer_site(Generator::Fields, 371, [0, -1], Kind::Mineshaft).unwrap();
        assert_eq!(
            marked.explorer_target(),
            Some([expected.origin[0], expected.origin[2]])
        );
        assert_eq!(actor.journal.used[&822], 1);
        assert_eq!(actor.chart.len(), (WINDOW * WINDOW) as usize);
        assert_eq!(life.atlas.next_sheet(), Some(1));
        let mut buyer = Explorer::default();
        buyer.pack.items.belt[0] = Some(marked);
        use_it(&mut life, &mut world, &mut buyer);
        assert!(!buyer.journal.used.contains_key(&822));
        buyer.journey.teleported(Dimension::Nether);
        let mut away = World::with_generator(371, Generator::Nether);
        use_it(&mut life, &mut away, &mut buyer);
        assert!(buyer.chart.is_empty());
        assert_eq!(buyer.pack.items.belt[0], Some(marked));
    }
}

#[test]
fn a_successful_map_uses_only_the_original_search_area_and_the_host_layer() {
    let mut world = World::with_generator(371, Generator::Fields);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(822));
    let act = |life: &mut Life, world: &mut World, actor: &mut Explorer, aim: Aim| {
        life.act(world, actor, aim, false, Some(Command::Use));
    };
    act(&mut life, &mut world, &mut actor, aim());
    let first = actor.pack.items.belt[0].unwrap();
    let elsewhere = Aim {
        feet: [8200.5, 100., 10240.5],
        ..aim()
    };
    act(&mut life, &mut world, &mut actor, elsewhere);
    assert_eq!(actor.pack.items.belt[0], Some(first));
    assert_eq!(actor.journal.used[&822], 1);
    actor.pack.items.belt[0] = Some(Stack::one(820));
    let mut away = World::with_generator(371, Generator::Nether);
    act(&mut life, &mut away, &mut actor, elsewhere);
    assert!(actor.chart.is_empty());
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(820)));
    assert!(!actor.journal.used.contains_key(&820));
}

#[test]
fn an_offhand_route_shares_no_destination_and_yields_to_an_ordinary_map() {
    let mut w = World::with_generator(371, Generator::Fields);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let blank = Stack::one(822);
    a.gear.offhand = Some(blank);
    l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    let route = a.gear.offhand.unwrap();
    assert!(route.explorer_target().is_some());
    let visible = a.offhand_view().unwrap();
    assert!(visible.valid());
    assert_eq!(visible.stack, blank);
    assert_eq!(route.public_cargo(), blank);
    let key = a.chart_key;
    assert!(!a.chart.is_empty());
    a.pack.items.belt[0] = Some(Stack::one(358));
    l.act(&mut w, &mut a, aim(), false, None);
    assert_ne!(a.chart_key, key);
    assert_eq!(a.gear.offhand, Some(route));
    assert_eq!(
        a.pack.items.belt[0].unwrap().map_dimension(),
        Some(Dimension::Overworld)
    );
    a.pack.items.belt[0] = None;
    l.act(&mut w, &mut a, aim(), false, None);
    assert_eq!(a.chart_key, key);
    assert!(!a.chart.is_empty());
}
